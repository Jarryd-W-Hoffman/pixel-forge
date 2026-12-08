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
2. Under **Mirror** in the side panel, choose **X**, **Y** or **Both**.
3. Draw. A dashed cyan guide shows each mirror line.

| Mode | Mirrors | Good for |
| --- | --- | --- |
| **X** | left ↔ right, across a vertical line | Characters and creatures facing you, symmetrical icons |
| **Y** | top ↔ bottom, across a horizontal line | Reflections in water, some tiles |
| **Both** | all four quarters | Gems, flowers, ornaments, round tiles |

Mirroring is shared by all the tools that use it, so it stays on when you switch between them.

## Tips

- **Odd widths have a centre column** that mirrors onto itself, which is ideal for a nose or a spine. Even widths have no centre: the mirror line runs between two columns.
- **Fill isn't mirrored.** Fill each side separately, or fill before drawing the mirrored outline.
- Draw the symmetrical base with mirroring on, then **turn it off** to add the small asymmetrical touches that bring a sprite to life.
