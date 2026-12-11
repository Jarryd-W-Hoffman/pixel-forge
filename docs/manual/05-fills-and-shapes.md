# Fills and shapes

Fill floods an area with colour, and Gradient floods it with a dithered blend. Line, rectangle and ellipse draw clean geometric shapes, previewed live while you drag.

![An ellipse outline split by a line, with the top half filled yellow and the fill options in the side panel.](images/fill.png)

## Fill

Press <kbd>G</kbd> and click. Left click fills with the primary colour, right click with the secondary.

| Option | What it does |
| --- | --- |
| **Contiguous** (on) | Fills only the area connected to where you clicked, spreading up, down, left and right. |
| **Contiguous** (off) | Fills **every** pixel on the layer that matches the one you clicked, wherever it is. Handy for recolouring. |
| **Tolerance** (0–255) | How different a pixel can be and still count as a match. At 0, only the exact colour matches. |

### How it works

Fill looks at the **current layer** (not the combined image), starts from the clicked pixel, and spreads to neighbours that match its colour. Diagonal neighbours aren't included, so a 1-pixel diagonal outline is enough to stop a fill.

```mermaid
flowchart LR
    S(("click")) --> P["pop a pixel"]
    P --> Q{"on canvas,<br/>not seen yet,<br/>matches?"}
    Q -- no --> P
    Q -- yes --> F["mark it,<br/>push its 4 neighbours"]
    F --> P
```

```text
matches(pixel, target, tolerance):
    every channel (R, G, B, A) differs from target by ≤ tolerance

flood_fill(start):
    target = layer[start]
    if not contiguous:
        return every pixel where matches(pixel, target)
    stack = [start];  seen = {}
    while stack not empty:
        p = stack.pop()
        if p off canvas or p in seen or not matches(layer[p], target): continue
        seen.add(p);  result.add(p)
        push p's left, right, up and down neighbours
    return result
```

If there's a [selection](08-selections.md), only pixels inside it are filled.

## Gradient

Press <kbd>D</kbd> and drag across the area to fill. The gradient runs from where you press (the primary colour) to where you let go (the secondary). Right-drag runs the other way.

![A dithered sky behind the potion: a gradient through the five-colour blue ramp, dragged from top to bottom around the bottle.](images/gradient.png)

- **What gets filled:** the [selection](08-selections.md), if there is one, otherwise the region under the press, chosen exactly as [Fill](#fill) chooses it (contiguous, with Fill's tolerance). So a gradient can fill a sky around a sprite without touching the sprite.
- **Dither** decides how colours meet. **Ordered 2×2, 4×4 and 8×8** use only your colours, mixed in a regular checker-like pattern: the classic pixel art look, and 8×8 gives the most in-between steps. **Smooth** blends to new colours instead (in [indexed mode](07-colour.md#indexed-mode) each blend snaps to the palette).
- **Through the palette ramp** steps through every colour of the [ramp you Shift+clicked](07-colour.md#the-palette) instead of just primary to secondary, dithering between each neighbouring pair.
- Hold <kbd>Shift</kbd> to snap the direction to horizontal, vertical or 45°. <kbd>Esc</kbd> cancels, and the whole gradient is one undo step.

### How it works

Each pixel's position along the drag is its projection onto the line from start to end. Ordered dithering then compares that position with a fixed threshold pattern, the **Bayer matrix**:

```text
t(p) = clamp( (p − start) · (end − start) / |end − start|², 0, 1 )

colour(p, stops):                          // stops = [primary, secondary] or the ramp
    s    = t(p) × (len(stops) − 1)
    seg  = floor(s);  frac = s − seg        // between stops[seg] and stops[seg + 1]
    smooth:  mix(stops[seg], stops[seg + 1], frac)
    dither:  stops[seg + 1] if frac > bayer(n, x, y) else stops[seg]

bayer(n, x, y):                            // n = 2, 4 or 8; built recursively
    M2 = [0 2]
         [3 1]
    M(2n)[y][x] = 4 · M2[y mod 2][x mod 2] + M(n)[y div 2][x div 2]
    threshold = (M(n)[y mod n][x mod n] + ½) / n²
```

Every level from 0 to n² − 1 appears once in an n×n Bayer matrix, spread as evenly as possible. So at 25% of the way between two colours, exactly a quarter of each n×n block takes the second colour, in a pattern that reads as an even tone.

## Line

Press <kbd>L</kbd> and drag from one end to the other. The line is drawn with the current brush size, so it can be thick.

**Hold Shift** to snap to horizontal, vertical or 45°:

```text
constrain_line(a, b):
    dx = b.x − a.x,  dy = b.y − a.y
    if |dx| > 2|dy|:  horizontal  → (b.x, a.y)
    if |dy| > 2|dx|:  vertical    → (a.x, b.y)
    otherwise:        45°         → square up the larger of |dx|, |dy|
```

### Isometric lines

Tick **Isometric lines** in the tool options and Shift also snaps to the **2:1** slopes (two across for one down, or one across for two down), the building block of isometric pixel art. The end point is put exactly on the slope, so the line is drawn in **even steps of two pixels**, with no odd step at the start as a plain line algorithm would give:

```text
exactly 2:1 (|dx| = 2|dy|):
    for i in 0 ..= |dx|:  pixel (a.x + i·sign(dx), a.y + (i / 2)·sign(dy))    // i / 2 rounds down
```

Any line drawn at exactly 2:1 gets these even steps, with or without Shift. The [isometric grid](20-drawing-aids.md#isometric-grid) shows the diamonds to draw along.

## Curve

Press <kbd>Shift</kbd>+<kbd>L</kbd>. A curve takes three goes:

1. **Drag** from the start to the end: a straight line.
2. **Click or drag** where the curve should bend toward. Both control points go there.
3. **Click or drag** again to set the second control point on its own, which finishes it.

Press <kbd>Enter</kbd> to keep the curve as it is at any step, or <kbd>Esc</kbd> to abandon it. It's a cubic Bézier, drawn with the brush:

```text
bezier(a, c1, c2, b):
    steps = 2 × (length of a→c1→c2→b)
    for t in 0, 1/steps, …, 1:
        p = (1−t)³a + 3(1−t)²t·c1 + 3(1−t)t²·c2 + t³b, rounded
        join p to the previous point with a line
```

## Polygon

Press <kbd>Shift</kbd>+<kbd>U</kbd>, then **click each corner** (drag to place a corner exactly). Click the first corner again, or press <kbd>Enter</kbd>, to close it; <kbd>Esc</kbd> abandons it. Hold <kbd>Shift</kbd> to snap the edge you're placing to 45°. **Filled** makes it solid, filling the pixels whose centres are inside, as the [lasso](08-selections.md) does.

The polygon and curve wait between clicks. Switching tool, layer or frame keeps what you've drawn so far.

## Contour

Press <kbd>Shift</kbd>+<kbd>Q</kbd> and draw round a shape. When you let go, the loop closes and fills, outline included: the quickest way to block in a silhouette.

## Rectangle and ellipse

![A house scene built from filled rectangles, an ellipse sun and two thick lines for the roof.](images/shapes.png)

Press <kbd>U</kbd> (rectangle) or <kbd>O</kbd> (ellipse) and drag from corner to corner.

- **Filled** in the side panel switches between an outline and a solid shape. Outlines use the brush size, filled shapes ignore it.
- **Hold Shift** for a perfect square or circle.
- Left drag uses the primary colour, right drag the secondary.

### How the preview works

While you drag, the layer goes back to how it was before the shape started, and the shape is drawn again at its new size, every frame. So shrinking a shape never leaves pieces behind, and when you let go, exactly what you saw becomes one undo step.

```text
press(p):   before = copy of layer;  start = p
drag(p):    layer = before                 # wipe the previous preview
            draw shape(start, p)
release():  history.push(diff(before, layer))
Esc:        layer = before                 # cancel the shape
```

The ellipse is drawn by testing each pixel's centre against the ellipse equation, which keeps small and even-sized ellipses symmetrical:

```text
ellipse(box, filled):
    centre = middle of box;  rx, ry = half the box size + 0.5
    inside(x, y) = ((x − cx) / rx)² + ((y − cy) / ry)² ≤ 1
    for each pixel in box where inside:
        if filled, or any of its 4 neighbours is outside:
            draw it
```

## Tips

- **Press Esc mid-drag** to cancel a shape, or a waiting polygon or curve.
- **Fill recolours a whole sprite** in one click: turn **Contiguous** off and click a colour. To change a colour across every frame, use [Replace colour](07-colour.md#replace-colour).
- **Gradients for skies and lighting:** select a region first to keep the gradient inside it, and use a ramp with 8×8 dither for the smoothest look.
- A little **tolerance** helps when filling over an imported image with slight colour noise.
- Shapes and lines honour [mirror drawing](06-mirror.md) and the [selection](08-selections.md).
