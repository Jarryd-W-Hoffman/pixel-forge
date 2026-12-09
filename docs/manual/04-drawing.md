# Drawing

The pencil and eraser are where most pixel art happens. Both draw with a square brush, join up fast strokes so there are no gaps, and record each stroke as a single undo step.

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
- The pencil **replaces** pixels rather than blending into them. Painting a half-transparent colour leaves exactly that colour, which is what you want in pixel art.
- A white-and-black outline under the pointer shows exactly which pixels the brush will cover.
- **Ink → Shading** turns the pencil into a shading brush that steps pixels along a palette ramp instead of painting. See [Colour → Shading](07-colour.md#shading).

## Eraser

Press <kbd>E</kbd>. The eraser works like the pencil, but makes pixels fully transparent. It uses the same brush size, pixel-perfect and mirror options.

## Brush size

Set **size** in the side panel (1 to 8), or press <kbd>[</kbd> and <kbd>]</kbd>. The brush is a square. Even sizes can't have an exact centre, so they lean up and to the left:

```text
brush square for size s at p:
    offset = (s − 1) / 2          # integer division
    pixels p − offset … p − offset + s − 1, in x and in y
```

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
- **Undo is per stroke**, so it's safe to draw in long strokes and undo the one that went wrong.
- **Locked and hidden [layers](09-layers-and-animation.md)** refuse to be painted, and the status bar says why.
