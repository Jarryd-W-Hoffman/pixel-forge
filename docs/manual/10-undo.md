# Undo and redo

Everything that changes your pixels can be undone: strokes, fills, shapes, moves, deletes, pastes and flips.

| Shortcut | Does |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> or <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Redo |

Both are also in the **Edit** menu, greyed out when there's nothing to undo or redo.

## What counts as one step

| You do | Steps |
| --- | --- |
| One pencil or eraser stroke, however long | 1 |
| One fill | 1 |
| Drag out one line, rectangle or ellipse | 1 |
| Select, move (with any number of drags and nudges), commit | 1 |
| Delete a selection, flip, paste and commit | 1 each |
| Change the canvas size | 1 |

The last **200** steps are kept, as long as they fit in the undo memory (256 MB by default, set in [Preferences](14-preferences.md)); past that, the oldest go first. Each [tab](02-projects-and-files.md#tabs) has its own history. Doing something new after undoing clears the redo steps.

## The history panel

**View → Undo history** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>H</kbd>) opens a floating window listing every step, oldest first, with the current one highlighted. Click any step to undo or redo straight to it. **Start** is the file as it was before the first step. Steps you've undone are greyed out below the current one until you do something new.

![The History window: Start, then Pencil, Add layer “Layer 2”, Pencil and Pencil (the current step, highlighted), with Add frame and Tween greyed out below as undone steps.](images/history.png)

Each step is named after what made it:

| Step | Named |
| --- | --- |
| A stroke, fill or shape | After the tool: **Pencil**, **Fill**, **Rectangle** … (**Pencil (tiles)** in tile mode) |
| A script or plugin | **Script: Drop shadow**, **Plugin: Count colours on save** |
| Tween, moving cels, an adjustment, a normal map, a tileset change | **Tween**, **Move cels**, **Hue / saturation**, **Normal map**, **Tileset** |
| Anything else | By what changed: **Add 2 frames**, **Add layer “Shading”**, **Delete layer**, **Canvas size 64×64**, **Tags**, **Palette**, **Layers**, **Frame timing**, **Edit pixels** |

```text
name(step):
    if the code that made it gave a name: that name
    else compare the document before and after:
        size changed      → "Canvas size W×H"
        frames added/gone → "Add N frames" / "Delete N frames"
        layers added/gone → "Add layer “name”" / "Delete N layers"
        then tags, palette, layer settings, slices, grid, sync targets, timing
        otherwise         → "Edit pixels"
```

## How it works

Storing a full copy of the image for every step would waste memory on big canvases. Instead, each step stores a **patch**: the smallest rectangle that contains every changed pixel, with its contents from before and after.

```mermaid
flowchart LR
    B["layer before<br/>(snapshot at press)"] --> D{"diff"}
    A["layer after<br/>(at release)"] --> D
    D -->|"bounding box of<br/>changed pixels"| P["Patch<br/>x, y, w, h<br/>before[w×h]<br/>after[w×h]"]
    P --> H[("undo stack<br/>max 200")]
```

```text
diff(before, after):
    box = smallest rectangle containing every i where before[i] ≠ after[i]
    if no pixel changed: record nothing
    return Patch(box, crop(before, box), crop(after, box))

undo():  patch = undo_stack.pop();  write patch.before into its box;  redo_stack.push(patch)
redo():  patch = redo_stack.pop();  write patch.after  into its box;  undo_stack.push(patch)
```

A stroke that changes a 5×3 area of a 512×512 canvas stores 15 pixels twice, not 262,144. A click that changes nothing (painting a pixel the colour it already is) records no step at all.

Changes to a document's structure, such as [resizing the canvas](02-projects-and-files.md#change-the-canvas-size) and adding, deleting, moving, merging or linking [layers, frames and cels](09-layers-and-animation.md), and changing tags, are stored as whole snapshots instead. They're rare, and simpler to get right that way.

## Tips

- **Undo during a drag?** Pixel Forge first cancels the stroke or shape you're drawing, then undoes the previous step.
- **Undo with a floating selection** commits it first, so the move is undone as a whole.
- **Esc cancels a shape mid-drag**, without creating a step to undo.
