# Fills and shapes

Fill floods an area with colour. Line, rectangle and ellipse draw clean geometric shapes, previewed live while you drag.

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

- **Press Esc mid-drag** to cancel a shape.
- **Fill recolours a whole sprite** in one click: turn **Contiguous** off and click a colour.
- A little **tolerance** helps when filling over an imported image with slight colour noise.
- Shapes and lines honour [mirror drawing](06-mirror.md) and the [selection](08-selections.md).
