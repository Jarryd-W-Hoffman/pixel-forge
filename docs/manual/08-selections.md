# Selections and the clipboard

A selection is a rectangle of pixels you can move, flip, clear, copy or paint inside, without touching the rest of the image.

![A selection around the potion's cork and neck, shown with marching ants, and its size in the status bar.](images/selection.png)

## How it works

A selection starts as a rectangle on top of the layer. The first time you move or flip it, its pixels are **lifted** into a *floating* block, leaving transparency behind. The block can then move around freely, even partly off the canvas, until it's **committed** back into the layer.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Marquee: drag with select tool
    Marquee --> Selected: release
    Marquee --> None: click without dragging
    Selected --> Floating: drag inside / arrow key / flip
    None --> Floating: paste
    Floating --> Floating: drag / nudge / flip
    Floating --> Selected: Enter or switch tool (commit)
    Floating --> Marquee: drag outside (commit)
    Floating --> None: click outside (commit)
    Selected --> None: Esc / Ctrl+D
    Floating --> None: Esc / Ctrl+D (commits first)
```

While it floats, the layer is rebuilt every time the block moves:

```text
lift(selection):
    pixels = copy of the selected rectangle
    before = copy of the layer              # for undo
    base   = layer with the rectangle cleared

move_to(x, y):
    layer = base
    for each pixel p of the block that isn't transparent:
        if (x, y) + p's offset is on the canvas:
            layer[that pixel] = p           # transparent pixels don't overwrite

commit():
    history.push(diff(before, layer))       # the whole lift-move-commit is one undo step
```

Because transparent pixels in the block don't overwrite what's underneath, you can drop a sprite with a transparent background on top of other art.

## Select

1. Press <kbd>M</kbd> for the select tool.
2. Drag across the pixels you want. The selection snaps to whole pixels and stays inside the canvas.
3. Its size and position show in the status bar, e.g. `sel 10×11 @ 11,1`.

- <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole canvas.
- Click anywhere without dragging (or press <kbd>Esc</kbd> or <kbd>Ctrl</kbd>+<kbd>D</kbd>) to deselect.

## Move and nudge

![The cork lifted out and moved to the right, still floating inside its marquee.](images/floating.png)

- **Drag inside** the selection with the select tool to pick the pixels up and move them. The pointer turns into a move cursor over the selection.
- **Arrow keys** nudge the selection one pixel at a time, or 8 pixels with <kbd>Shift</kbd>. The first nudge lifts it.
- **Commit** with <kbd>Enter</kbd> or by switching to another tool, and the selection stays. Clicking outside commits and deselects, and dragging outside commits and starts a new selection. Using a drawing tool commits first, too.

## Delete

<kbd>Delete</kbd> or <kbd>Backspace</kbd> clears the selected pixels to transparent. If the selection is floating, the lifted pixels are thrown away and the hole they left stays.

## Flip

**Image → Flip selection horizontally** or **vertically**. With no selection, the same menu flips the whole layer instead.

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
- **Undo while floating** commits the block and then undoes the move, putting everything back where it started.
