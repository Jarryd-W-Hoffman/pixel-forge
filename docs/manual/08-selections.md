# Selections, transforms and the clipboard

A selection is any group of pixels (a rectangle, a freehand loop, everything of one colour, or a mix of them) that you can move, flip, rotate, scale, outline, clear, copy or paint inside, without touching the rest of the image.

![A selection around the potion's cork and neck, shown with marching ants, and its size in the status bar.](images/selection.png)

## How it works

A selection is a **bounding box plus a mask**: which pixels inside the box are selected. A plain rectangle needs no mask. The first time you move, flip or transform a selection, its pixels are lifted. The first time you move or flip it, its pixels are **lifted** into a *floating* block, leaving transparency behind. The block can then move around freely, even partly off the canvas, until it's **committed** back into the layer.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Marquee: drag (select / lasso) or click (wand)
    Marquee --> Selected: release
    Marquee --> None: click without dragging
    Selected --> Floating: drag inside / arrow key / flip
    None --> Floating: paste
    Floating --> Floating: drag / nudge / flip
    Floating --> Selected: Enter or switch tool (commit)
    Floating --> Marquee: drag outside (commit)
    Floating --> None: click outside (commit)
    Selected --> None: Esc / Ctrl+D
    Floating --> Selected: Esc (puts the pixels back)
    Floating --> None: Ctrl+D (commits first)
```

While it floats, the layer is rebuilt every time the block moves:

```text
lift(selection):
    pixels = the selection's box, with unselected pixels clear
    before = copy of the layer              # for undo
    base   = layer with the selected pixels cleared

move_to(x, y):
    layer = base
    for each pixel p of the block that isn't transparent:
        if (x, y) + p's offset is on the canvas:
            layer[that pixel] = p           # transparent pixels don't overwrite

commit():
    history.push(diff(before, layer))       # the whole lift-move-commit is one undo step
```

Because transparent pixels in the block don't overwrite what's underneath, you can drop a sprite with a transparent background on top of other art.

## Select a rectangle

1. Press <kbd>M</kbd> for the select tool.
2. Drag across the pixels you want. The selection snaps to whole pixels and stays inside the canvas.
3. Its size and position show in the status bar, e.g. `sel 10×11 @ 11,1`.

- <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole canvas.
- Click anywhere without dragging (or press <kbd>Esc</kbd> or <kbd>Ctrl</kbd>+<kbd>D</kbd>) to deselect.
- Changed your mind about a move? <kbd>Esc</kbd> while the block is still floating puts the pixels back where they were, as if you'd never moved them (a paste goes away). A second <kbd>Esc</kbd> deselects.
- Undo and redo bring the selection outline back with the pixels, so after undoing a move the outline is where the pixels are.

## Lasso

Press <kbd>Q</kbd> and draw a loop around the pixels you want. You don't need to close it: when you let go it closes back to where you started. Pixels whose centres are inside the loop are selected, and so is every pixel along the line itself, so a quick scribble along an edge still picks something up.

![A lasso loop around the potion's body, with the highlight taken out again by an Alt+lasso: the marching ants follow the shape pixel by pixel.](images/lasso.png)

```text
lasso(points):
    selected = every pixel on the lines between the points (closing the loop)
    for each row y:
        xs = where the polygon's edges cross the row through pixel centres (y + ½)
        sort xs; between each pair (x0, x1): select pixels whose centres lie inside
```

This is the **even-odd rule**: a loop that crosses itself leaves a hole where it overlaps, just as a scanline crosses an edge into and out of the shape.

## Magic wand

Press <kbd>W</kbd> and click a colour. The wand selects the pixels [Fill](05-fills-and-shapes.md#fill) would fill from there, using the same two options, shown in the side panel:

- **Tolerance** (0–255): how different a colour can be and still count.
- **Contiguous**: on, only the connected area; off, that colour everywhere on the layer.

![The magic wand: the potion's glow clicked, then the cork Shift+clicked to add it.](images/magic-wand.png)

The wand looks at the current layer only.

## Add and subtract

Every selection tool can build on the selection you have:

| Hold | While you | Does |
| --- | --- | --- |
| nothing | select | Replace the selection |
| <kbd>Shift</kbd> | select | **Add** to it |
| <kbd>Alt</kbd> | select | **Subtract** from it |

Mix the tools freely: wand-select a sprite, Shift+lasso a shadow next to it, then Alt+marquee a corner away. Behind the scenes both selections become canvas-sized masks, combined pixel by pixel (`a OR b` to add, `a AND NOT b` to subtract), then shrunk back to their bounding box.

## Move and nudge

![The cork lifted out and moved to the right, still floating inside its marquee.](images/floating.png)

- **Drag inside** the selection with the select or lasso tool to pick the pixels up and move them. The pointer turns into a move cursor over the selection.
- **Arrow keys** nudge the selection one pixel at a time, or 8 pixels with <kbd>Shift</kbd>. The first nudge lifts it.
- **Commit** with <kbd>Enter</kbd> or by switching to another tool, and the selection stays. Clicking outside commits and deselects, and dragging outside commits and starts a new selection. Using a drawing tool commits first, too.

## Delete

<kbd>Delete</kbd> or <kbd>Backspace</kbd> clears the selected pixels to transparent. If the selection is floating, the lifted pixels are thrown away and the hole they left stays.

## Flip

**Image → Flip selection horizontally** or **vertically**. With no selection, the same menu flips the whole layer instead.

## Rotate and scale

**Image → Rotate selection 90° clockwise / anticlockwise / 180°** turn it exactly: every pixel moves, none is lost or made up.

**Image → Rotate and scale selection…** turns it by any angle and scales it from 10% to 800%:

![The Rotate and scale dialog: 30°, 100%, using RotSprite.](images/transform-dialog.png)

With no selection, these menu items work on the **whole layer**. Either way, the result **floats**: it's centred where the original was, and you can drag or nudge it into place before pressing <kbd>Enter</kbd>. Anything that ends up off the canvas is cut off when it's committed. Undo puts the original back.

### RotSprite

Rotating pixel art by anything but a quarter turn is hard: each new pixel has to come from *some* old pixel, and doing that naively (**nearest neighbour**) leaves lines doubled in places and broken in others. **RotSprite** (the default) fixes most of that by smoothing the art before turning it:

![The potion rotated 30°: nearest neighbour on the left has ragged, doubled edges and a broken highlight; RotSprite on the right keeps the outline one pixel wide and the shapes clean.](images/rotsprite.png)

```text
rotsprite(pixels, angle, scale):
    big = scale2x(scale2x(scale2x(pixels)))      // 8× bigger, smoothed
    out = a box just big enough for the turned, scaled block
    for each pixel (x, y) of out:
        p = its centre, relative to out's centre
        q = rotate p by −angle, then divide by scale     // back into the source
        out[x, y] = big[8 × (q + source centre)]         // the nearest smoothed pixel

scale2x(pixels):                                 // also called EPX
    each pixel P becomes 2×2; with neighbours A (up), B (right), C (left), D (down):
        top-left     = A if C == A and C ≠ D and A ≠ B, else P
        top-right    = B if A == B and A ≠ C and B ≠ D, else P
        bottom-left  = C if D == C and D ≠ B and C ≠ A, else P
        bottom-right = D if B == D and B ≠ A and D ≠ C, else P
```

Scale2x only ever copies existing colours, so the result stays in your palette. It rounds diagonal steps into smooth slopes, and the 8× copy gives the rotation enough detail to keep edges one pixel wide. Pixels just off the edge count as clear, which suits sprites drawn on a transparent background.

**Rotating several times** smooths each time: for the cleanest result, rotate once, by the total angle.

## Outline

**Image → Outline…** draws a one-pixel outline around the art on the current cel, in any colour (it starts as the darkest colour in your palette). The dialog opens beside the canvas and shows a preview of the frame as it would look, so you can try the options before committing:

![The potion with a yellow outline added around it.](images/outline.png)

- **Outside** puts the outline on the clear pixels touching the art. **Inside** recolours the art's own edge pixels.
- **Round** corners only count neighbours up, down, left and right. **Square** counts diagonal neighbours too.
- With a selection, only pixels inside it change. It's one undo step.
- In an animation, **Frames** outlines the layer on **This frame**, the **Selected frames** (<kbd>Shift</kbd>-click frame numbers) or **All frames** at once, still one undo step. Linked cels are outlined once, not once per frame.

```text
outline(colour, place, corners):
    near = 4 neighbours (round) or 8 (square)
    for each pixel p:
        outside: if p is clear and any neighbour is solid → colour
        inside:  if p is solid and any neighbour is clear (or off the canvas) → colour
```

## Cut, copy and paste

| Shortcut | Does |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> | Copy the selection |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> | Copy it, then clear it |
| <kbd>Ctrl</kbd>+<kbd>V</kbd> | Paste as a floating block, ready to move |

Copying goes to **two places**: Pixel Forge's own clipboard, and the **system clipboard as an image**, so you can paste straight into a chat, a document or another image editor.

Pasting works the other way too:

```mermaid
flowchart TD
    V["Ctrl+V"] --> Q{"what's on the<br/>system clipboard?"}
    Q -- "an image" --> I["paste that image<br/>at the top-left"]
    Q -- "text" --> P["paste Pixel Forge's<br/>own clipboard"]
    P --> W{"fits where it<br/>was copied from?"}
    W -- yes --> Same["same position"]
    W -- no --> TL["top-left"]
```

Pasting switches to the select tool so you can drag the pasted pixels into place straight away.

> **Note:** if the system clipboard is completely empty, the window system sends Pixel Forge nothing for <kbd>Ctrl</kbd>+<kbd>V</kbd>. In that case, use **Edit → Paste**.

## Paint inside a selection

While there's a selection (and it isn't floating), the pencil, eraser, fill and shapes only change pixels **inside** it. It works like masking tape: select an area, then scribble or fill freely without going over the edges.

```text
plot(p):
    if a selection exists and p is outside it: skip
```

## Tips

- **Duplicate a part of a sprite:** select it, <kbd>Ctrl</kbd>+<kbd>C</kbd>, <kbd>Ctrl</kbd>+<kbd>V</kbd>, then drag the copy into place.
- **Make a mirrored copy:** copy and paste, then **Image → Flip selection horizontally**.
- **Paint behind a sprite:** wand-click the clear background, and painting stays off the sprite.
- **Outline a sprite for a game:** put it on its own layer, then **Outline** outside with square corners for a bold, readable silhouette.
- **Undo while floating** commits the block and then undoes the move, putting everything back where it started.
