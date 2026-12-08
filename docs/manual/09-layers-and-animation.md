# Layers and animation

Stack your art on **layers**, so you can change the outline without touching the colours, or hide a sketch. Add **frames** to animate it, see the neighbouring frames faintly with **onion skin**, play it back, and [export it](11-exporting.md#export-an-animation) as a GIF or sprite sheet.

![The potion split into four layers: a locked background, the potion, sparkles at 70% opacity and a hidden sketch.](images/layers.png)

## How layers work

Every frame has one image per layer. The canvas shows them combined from the bottom up, each blended by its opacity, skipping hidden layers.

```mermaid
flowchart BT
    B["Background 🔒"] --> P["Potion"]
    P --> S["Sparkles · 70%"]
    S --> K["Sketch (hidden)"]
    K -.->|"skipped"| C["what you see"]
    S -->|"blend at 70%"| C
```

```text
composite(frame):
    out = transparent
    for layer in layers, bottom to top:
        if layer.visible:
            for each pixel i:
                out[i] = blend(out[i], frame.layers[layer][i], layer.opacity)
    return out

blend(dst, src, opacity):                 # "source over", straight alpha
    a = src.alpha × opacity / 255
    out.alpha = a + dst.alpha × (1 − a)
    out.rgb   = (src.rgb × a + dst.rgb × dst.alpha × (1 − a)) / out.alpha
```

## The layers panel

The panel is on the right, under the tool options. The top layer is listed first, like a pile of sheets.

| Control | Does |
| --- | --- |
| 👁 eye | Show or hide the layer |
| 🔒 padlock | Lock or unlock the layer |
| Click the name | Make it the current layer: the one you paint on |
| Double-click the name | Rename it (<kbd>Enter</kbd> keeps the name, <kbd>Esc</kbd> cancels) |
| **New** | Add an empty layer above the current one |
| **Duplicate** | Copy the current layer, in every frame |
| **Delete** | Delete the current layer (there's always at least one) |
| **Up** / **Down** | Move the current layer up or down the stack |
| **Merge down** | Blend the current layer, at its opacity, into the one below |
| **opacity** slider | How see-through the current layer is (0–100%) |

You can't paint on a **locked** or **hidden** layer. Pixel Forge tells you why in the status bar instead of silently doing nothing.

## How animation works

![A six-frame bouncing ball: frame 3 is current, with the frames before and after showing faintly in red and blue.](images/animation.png)

An animation is a list of frames, and each frame has its own **duration**. The timeline along the bottom of the window shows a thumbnail of every frame.

```mermaid
flowchart LR
    F1["1 · 90 ms"] --> F2["2 · 90 ms"] --> F3["3 · 90 ms"] --> F4["4 · 90 ms"] --> F5["5 · 90 ms"] --> F6["6 · 90 ms"]
    F6 -->|"loops"| F1
```

Layers are shared by every frame. Adding, hiding, locking or renaming a layer affects the whole animation, but each frame has its own pixels on that layer.

## Work with frames

1. **New** adds a blank frame after the current one, with the same duration.
2. **Duplicate** copies the current frame. This is usually the quickest way to animate: copy, then change what moves.
3. Click a thumbnail, or press <kbd>,</kbd> and <kbd>.</kbd>, to go to the previous or next frame.
4. **Move left** and **Move right** reorder frames. **Delete** removes the current one.
5. Set **Duration** in milliseconds (10 to 10,000). The frames per second are shown next to it. **All frames** gives every frame the same duration.

Adding, deleting and moving frames (and layers) are each one [undo](10-undo.md) step. Visibility, lock, opacity, names and durations aren't undo steps, but they do count as unsaved changes.

## Onion skin

With **Onion skin** on (it is by default), the previous frame shows faintly in red and the next frame in blue, under the current one. They're drawn for reference only: they're never painted or exported.

The first and last frames wrap around, because animations loop: the first frame shows the last one as its "previous".

```text
onion_composite(frame):
    out = transparent
    for (neighbour, tint) in [(frame − 1, red), (frame + 1, blue)]:   # wrapping
        if neighbour != frame:
            for each pixel p of composite(neighbour) that isn't transparent:
                out = blend(out, ¾ of the way from p to tint, 80 / 255)
    return blend(out, composite(frame), fully)
```

## Play it back

Press **Play** (or <kbd>P</kbd>) to loop the animation on the canvas at its real speed. Onion skin is hidden while it plays. Press **Pause**, step to a frame, or start drawing to stop.

Playback keeps real time. If the computer is briefly busy, it skips ahead rather than slowing down:

```text
advance(frame, started, now):
    while now − started ≥ duration(frame):
        started += duration(frame)
        frame = (frame + 1) mod frame_count
    return frame, started
```

## Memory

Every frame stores every layer, so a big canvas with many frames and layers adds up: 256×256 pixels × 10 layers × 50 frames is about 128 MB. Undo history is capped at 256 MB as well as at 200 steps, dropping the oldest steps first.

## Tips

- **Keep the outline on its own layer** above the colours, so you can recolour without redrawing.
- **Sketch on a layer at low opacity**, draw the clean version on a new layer above it, then hide or delete the sketch.
- **Animate with Duplicate**, not New: you only redraw what changes.
- **Hold the key poses longer.** Give the landing or impact frame a longer duration than the in-betweens.
