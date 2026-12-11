# Mirror drawing

Lots of pixel art is symmetrical: characters face forward, icons balance. With mirror drawing on, you draw one half and Pixel Forge draws the other.

![A butterfly drawn with X mirroring. Only the left half was drawn; a dashed guide runs down the middle.](images/mirror.png)

## How it works

Every pixel the brush paints is also painted at its reflection across the middle of the canvas. On a canvas `w` pixels wide, the reflection of column `x` is column `w − 1 − x`.

```mermaid
flowchart LR
    P["you paint (x, y)"] --> X{"mirror?"}
    X -- Off --> A["(x, y)"]
    X -- X --> B["(x, y) and (w−1−x, y)"]
    X -- Y --> C["(x, y) and (x, h−1−y)"]
    X -- Both --> D["all four corners:<br/>(x, y) (w−1−x, y)<br/>(x, h−1−y) (w−1−x, h−1−y)"]
```

```text
mirror_points(x, y):
    mx = width − 1 − x
    my = height − 1 − y
    Off:  [(x, y)]
    X:    [(x, y), (mx, y)]
    Y:    [(x, y), (x, my)]
    Both: [(x, y), (mx, y), (x, my), (mx, my)]
    (duplicates removed, so the centre line isn't painted twice)
```

The brush is stamped around each mirrored point, so thick brushes mirror correctly too.

## Use it

1. Choose the pencil, eraser, line, rectangle or ellipse.
2. Under **Mirror** in the side panel, choose **X**, **Y**, **Both** or **Radial** (see [Radial symmetry](#radial-symmetry)).
3. Draw. A dashed cyan guide shows each mirror line.

| Mode | Mirrors | Good for |
| --- | --- | --- |
| **X** | left ↔ right, across a vertical line | Characters and creatures facing you, symmetrical icons |
| **Y** | top ↔ bottom, across a horizontal line | Reflections in water, some tiles |
| **Both** | all four quarters | Gems, flowers, ornaments, round tiles |

Mirroring is shared by all the tools that use it, so it stays on when you switch between them.

## Radial symmetry

**Radial** copies every pixel round the centre of the canvas, like spokes of a wheel: draw one slice of a snowflake, a mandala, a flower, a sun or a round shield and get the whole thing.

![A snowflake on a 33×33 canvas, drawn with Radial mirroring at 8 spokes with Kaleidoscope on. Only five short strokes were drawn; dashed spokes run out from the centre.](images/radial.png)

1. Under **Mirror**, choose **Radial**.
2. Set **Spokes**: how many copies, from 2 to 16. 4 and 8 are the crispest, because quarter turns land exactly on pixels.
3. Tick **Kaleidoscope** to reflect each copy as well. Each slice is then mirrored like a real snowflake, which doubles the copies (8 spokes give 16).
4. Draw near one spoke. Dashed lines show the spokes.

```text
radial_points(p, spokes, kaleidoscope):
    centre = ((w − 1) / 2, (h − 1) / 2)
    d = p − centre
    for k in 0 .. spokes:
        turn d by k × 360° / spokes, add the centre, round to the nearest pixel
        if kaleidoscope: also turn (d.x, −d.y)        // the reflection
    (duplicates removed)
```

Turns other than quarter turns land between pixels and are rounded, so with 6 or 12 spokes a long straight stroke can come out slightly uneven in some copies. Short strokes and dots look best.

## Mirror across a curve

**Curve** reflects across a line you draw yourself, straight or bent: the midrib of a curled leaf, the spine of a creature turning its head, the centre of a bent wing, feather or banner. Draw one side and the other follows the bend.

![A curled leaf on a 48×40 canvas. Only the midrib, one half of the outline and the veins on one side were drawn; the other half of the outline and its veins appeared by themselves, bending with the leaf. A dashed line marks the midrib, which is the mirror's curve. The side panel shows Mirror set to Curve, with Redraw the curve and Clear.](images/curve-mirror.png)

1. Under **Mirror**, choose **Curve**, then click **Draw the curve** (or find "Draw the mirror's curve" in the [command palette](25-commands-and-focus.md)).
2. Drag along the canvas where the mirror should run. It's smoothed as you let go, shown as a dashed line, and nothing is painted.
3. Draw on one side. Pencil, eraser, lines and shapes are reflected across the curve.

**Redraw the curve** replaces it and **Clear** removes it. Past its ends, the curve carries straight on.

### How it reflects

Each point is reflected across the curve where the curve is closest to it, that is, across the line that just touches the curve there. On a straight curve that's an ordinary mirror. On a bent one the reflection bends too: what you draw on the inside of a bend comes out longer on the outside, and the other way round, by about (radius + distance) ÷ (radius − distance). So the mirror works best for details close to the curve. Far from a tight bend, shapes stretch a lot.

```text
the curve: the dragged pixels, corners cut twice (Chaikin), then a point every pixel,
           each with a normal (across the curve, averaged over its two sides)

reflect(p):
    find the closest point q on the curve (the end pieces carry on straight)
    n = the normal at q, blended between its two neighbouring points
    d = (p − q) · n                 # how far p is from the curve, and which side
    return p − 2 d n
```

Pixels need a little more care than points:

- **A stroke's image is a stroke too.** As you drag, a second pencil follows the reflection of the pointer, joining its pixels up and removing L-corners the way [pixel perfect](04-drawing.md#pixel-perfect) does. One-pixel lines stay one pixel wide and clean on both sides.
- **Shapes and stamps are sampled backwards.** For each pixel painted, the pixels around its reflection whose own reflection lands back on it are painted too. That's nearest-neighbour sampling, as when rotating art, so filled shapes come out with no holes where the reflection stretches, and no doubled pixels where it squeezes.

## Tips

- **Keep it close.** The curve mirror is at its best for details within a few pixels of a gentle curve. Far from a tight bend, the far side stretches out of shape.

- **Odd widths have a centre column** that mirrors onto itself, which is ideal for a nose or a spine. Even widths have no centre: the mirror line runs between two columns.
- **Fill isn't mirrored.** Fill each side separately, or fill before drawing the mirrored outline.
- Draw the symmetrical base with mirroring on, then **turn it off** to add the small asymmetrical touches that bring a sprite to life.
