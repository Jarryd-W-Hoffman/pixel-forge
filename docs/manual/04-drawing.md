# Drawing

The pencil and eraser are where most pixel art happens. Both draw with a square, round or angled brush (or one you cut from your art), join up fast strokes so there are no gaps, and record each stroke as a single undo step. Inks change *how* paint lands, and the spray, blur and jumble tools sit alongside the pencil.

![Four strokes drawn with brush sizes 1, 2, 3 and 4.](images/brushes.png)

## How it works

A stroke is a **press**, any number of **drags**, and a **release**. The pointer jumps between frames when you move quickly, so each drag joins the last point to the new one with a straight line, and the brush is stamped at every pixel on that line.

```mermaid
sequenceDiagram
    participant You
    participant Canvas
    participant Layer
    participant History
    You->>Canvas: press at (3,4)
    Canvas->>Layer: snapshot "before", stamp brush at (3,4)
    You->>Canvas: drag to (9,6)
    Canvas->>Layer: stamp brush along line (3,4)→(9,6)
    You->>Canvas: drag to (15,5)
    Canvas->>Layer: stamp brush along line (9,6)→(15,5)
    You->>Canvas: release
    Canvas->>History: one patch = diff(before, after)
```

```text
press(p):
    before = copy of the layer
    plot(p)
    last = p

drag(p):
    for q in bresenham_line(last, p), skipping the first point:
        plot(q)
    last = p

release():
    history.push(diff(before, layer))      # the whole stroke is one undo step

plot(p):
    for each mirror image m of p:           # see Mirror drawing
        for each pixel s in the brush square centred on m:
            if s is on the canvas and inside the selection (if any):
                layer[s] = colour           # replaced, not blended
```

The line between points uses **Bresenham's algorithm**, which picks exactly one pixel per step along the longer axis, so lines are one pixel thick with no gaps and no doubled pixels:

```text
bresenham_line(a, b):
    dx = |b.x − a.x|,  dy = −|b.y − a.y|
    sx = sign(b.x − a.x),  sy = sign(b.y − a.y)
    err = dx + dy
    loop:
        emit (x, y)
        if (x, y) == b: stop
        e2 = 2 × err
        if e2 ≥ dy: err += dy; x += sx
        if e2 ≤ dx: err += dx; y += sy
```

## Pencil

Press <kbd>B</kbd>, or choose the pencil at the top of the tool strip.

- **Left-drag** paints the primary colour, **right-drag** the secondary.
- With the **Simple** ink the pencil **replaces** pixels rather than blending into them. Painting a half-transparent colour leaves exactly that colour, which is what you want in pixel art. Other [inks](#inks) blend, paint only inside the art, or paint behind it.
- A white-and-black outline under the pointer shows exactly which pixels the brush will cover, in the brush's own shape.

## Eraser

Press <kbd>E</kbd>. The eraser works like the pencil, but makes pixels fully transparent. It uses the same brush size, pixel-perfect and mirror options.

## Brush size

Set **size** in the side panel (1 to 32), or press <kbd>[</kbd> and <kbd>]</kbd>. Even sizes can't have an exact centre, so they lean up and to the left:

```text
brush square for size s at p:
    offset = (s − 1) / 2          # integer division
    pixels p − offset … p − offset + s − 1, in x and in y
```

## Brush shape

![A round brush stroke recoloured along its top by a lock-alpha stroke, a zigzag drawn with a 45° line nib (thick one way, thin the other), and a heart cut out as a custom brush and stamped three times.](images/brush-shapes.png)

Under the size, **Shape** picks:

| Shape | Covers |
| --- | --- |
| **Square** | Every pixel of the size × size square |
| **Circle** | The pixels whose centres are inside the circle (with a little give, so small circles aren't diamonds) |
| **Line** | A line `size` pixels long at the **angle** you set: a calligraphy nib. Strokes across the nib are thick, strokes along it are thin |

```text
line nib of size s at angle θ:
    half = (s − 1) / 2 / max(|cos θ|, |sin θ|)    # s pixels long at any angle
    line from −half·(cos θ, −sin θ) to +half·(cos θ, −sin θ)
when a stroke steps diagonally, also stamp the corner between,
so a thin nib never leaves a row of holes
```

## Custom brushes

Select some pixels and press <kbd>Ctrl</kbd>+<kbd>B</kbd> (**Edit → New brush from selection**). The selection becomes the brush and the pencil is picked:

- **Left-drag** paints the brush's own colours, as a stamp.
- **Right-drag** paints its *shape* in the secondary colour, handy for outlines or shadows.
- Clear pixels in the brush are skipped, so it can be any shape. It's centred under the pointer.

The side panel shows a picture of it; **Back to a shape brush** forgets it. Custom brushes can be up to 256×256.

## Inks

**Ink** in the side panel says how paint meets what's already there. It applies to the pencil, spray, line, curve, shapes, polygon, contour and fill. The eraser always clears.

| Ink | Paints |
| --- | --- |
| **Simple** | The colour, replacing the pixel, transparency and all |
| **Blend** | The colour laid over the pixel: a half-transparent colour mixes in |
| **Lock alpha** | Only pixels that are already there, keeping their transparency. Recolour or shade inside a sprite without going over its edge |
| **Behind** | Only where it shows: clear pixels take the colour, see-through ones get it behind them, solid ones don't change. Add a background or an outline behind finished art |
| **Shading** | (Pencil) Steps pixels along a palette ramp. See [Colour → Shading](07-colour.md#shading) |
| **Dither** | A pattern in your two colours: the primary where the pattern is on, the secondary where it's off. See [Dither ink](#dither-ink) below |

```text
apply(ink, dst, src):
    Simple, Shading: src
    Blend:           src over dst
    Lock alpha:      dst clear ? dst : (src over opaque dst) with dst's alpha
    Behind:          dst over src
```

### Dither ink

Dithering mixes two colours into a pattern so the eye sees a shade between them: skies, shadows, textures and soft edges in pixel art. With the **Dither** ink every pixel you paint, fill or draw a shape over takes the **primary** colour where the pattern is on and the **secondary** where it's off.

![A 48×32 landscape painted with filled rectangles in the Dither ink: a light sky (ordered, 4/16) over blue, a checkerboard of greens for hills, diagonal brown lines for the ground, and a white cloud dithered over the sky with a clear secondary, so the sky shows through. The tool options show the Dither ink, the Ordered pattern at 8/16, and a swatch of it.](images/dither.png)

| Pattern | Density | Looks like |
| --- | --- | --- |
| **Ordered** | 1/16 to 15/16 | Pixels spread as evenly as possible (a 4×4 Bayer matrix). 8/16 is a checkerboard, 4/16 and 12/16 the classic quarter tones |
| **Rows**, **Columns** | Every 2 to 8 px | Stripes: scanlines, planks, rain |
| **Diagonal /**, **Diagonal \** | Every 2 to 8 px | Hatching: shadows, glass, slopes |
| **Dots** | Every 2 to 8 px | A grid of dots: stars, sparkles, a light texture |

- **Right click** paints with the colours swapped, so the same pattern gives the inverse shade.
- **A clear secondary** (transparent) makes the off pixels leave whatever is there: dither one colour *over* existing art, as the cloud in the picture does.
- The pattern is fixed to the **canvas**, not to each stroke: two fills, or a stroke and a fill, that meet join up with no seam.
- It works with the pencil and its brushes, the spray, lines, curves, rectangles, ellipses, polygons, contours and the fill. For a blend across a whole area, from one colour to another, use the [gradient](05-fills-and-shapes.md) instead.

```text
paint pixel (x, y) with colour, other:
    if ink is Dither and not pattern.on(x, y):
        if other is clear: leave the pixel
        else: colour = other
    pixel = colour

pattern.on(x, y):
    Ordered:   bayer4(x, y) rank < density        // rank 0..15
    Rows:      y mod every == 0
    Columns:   x mod every == 0
    Diagonal:  (x + y) mod every == 0
    Dots:      x mod every == 0 and y mod every == 0
```

## Spray

Press <kbd>Shift</kbd>+<kbd>B</kbd> (or right-click the pencil's button). Hold the button down to scatter single pixels inside a circle; it keeps spraying while you hold still. **Radius** sets how far the dots go, **speed** how many land each moment. Good for foliage, dirt, sparkle and texture.

## Blur and jumble

![Spray scattered in green, a yellow shape drawn with the contour tool, a blue curve bent with two clicks, and a red polygon waiting for its last corner.](images/more-tools.png)

Both work with the brush, over what's already on the layer:

- **Blur** (<kbd>R</kbd>) softens: each pixel under the brush becomes the average of itself and its 8 neighbours, weighted by how opaque they are. Good for soft shadows and glows before you reduce colours.
- **Jumble** (<kbd>Shift</kbd>+<kbd>R</kbd>) shuffles: each pixel under the brush swaps with a random neighbour. No colour is added or lost, so it roughens edges and textures while staying in your palette.

## Pixel perfect

![Top: a curve drawn with pixel perfect off, with doubled corner pixels where it steps. Bottom: the same curve with it on, a clean staircase.](images/pixel-perfect.png)

When you draw a curve by hand, the pointer passes through the pixel *beside* each diagonal step, leaving little "L" corners that make lines look thick and jagged (the red curve above). With **Pixel perfect** on, the pencil spots each L as it happens and puts the corner pixel back the way it was (the green curve).

It's on by default, and only applies to 1-pixel brushes, where it matters.

```text
after painting each new point c:
    path.push(c)
    if path has at least 3 points:
        a, b, c = last three points
        if a and c touch diagonally (|a.x − c.x| == 1 and |a.y − c.y| == 1):
            restore b from "before"        # b was the corner of an L
            remove b from path
```

## Eyedropper

Press <kbd>I</kbd>, then click a pixel to make its colour your primary (or right-click for the secondary). Drag to sample continuously, and watch the colour box in the side panel follow the pointer.

**Shortcut:** with any drawing tool, hold <kbd>Alt</kbd> and click. You pick the colour without changing tools, and nothing is painted.

The eyedropper picks the **visible** colour: what you see on the canvas, with all layers combined.

## Tips

- **Draw outlines with a 1-pixel pencil and pixel perfect on**, then fill.
- **Shade inside a sprite** with the **Lock alpha** ink, so a big brush never spills over the edge.
- **Tools share a button** in the tool strip: a small corner mark means there's more. Right-click it to pick another, and the button remembers your choice.
- **Undo is per stroke**, so it's safe to draw in long strokes and undo the one that went wrong.
- **Locked and hidden [layers](09-layers-and-animation.md)** refuse to be painted, and the status bar says why.
