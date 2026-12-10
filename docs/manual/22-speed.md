# Speed on big canvases

Pixel Forge is built for sprites, but it stays quick on big work too: canvases up to 4096×4096, many layers, and long animations. This chapter explains what it does to keep up and what it costs. You don't need any of it to draw. It's here for when you open something big and wonder what to expect.

## What to expect

Measured on a laptop with a 4-core, 8-thread Intel Core i7-10510U and 16 GB of memory, optimised build, with other programs running. A frame is one screen update; the screen shows about 60 a second, so anything under 16 ms a frame is smooth.

| | Before | Now |
| --- | --- | --- |
| Drawing, any canvas up to 4096×4096 | about 1 ms a frame | about 1 ms a frame |
| Moving the pointer, playing an animation | about 1 ms a frame | about 1 ms a frame |
| Redrawing everything, 2048×2048 with 8 layers | 400 ms | 80–120 ms |
| Bucket fill of the whole 2048×2048 layer | 470 ms | about 100 ms |
| Undo a stroke on it | 400 ms (redrew everything) | about 20 ms |
| Undo the fill | 430 ms | about 105 ms |
| Add a layer to it | over 300 ms, and it emptied the undo history | about 100–150 ms, history kept |
| Autosave of it (every minute while you work) | 1.7 s pause | no pause |
| Save it as `.pxf` | 1.6 s | about 1 s |
| Open that `.pxf` | 700 ms | 350 ms |
| Export 120 frames of 256×256 (12 layers) as a GIF | 3.0 s | 0.6–0.8 s |
| … as a packed sprite sheet | 1.3 s | about 0.45 s |

Times vary by 20–40% from run to run with whatever else the computer is doing. In the browser everything runs on one thread, so the jobs that use every core here (big redraws, exports, opening) don't speed up there; the rest (partial redraws, shared undo snapshots, the faster blend) do.

## How it works

```mermaid
flowchart LR
    stroke["a stroke"] --> damage["damage: the rectangle it touched"]
    damage --> small{"less than half<br/>the canvas?"}
    small -- yes --> region["composite that rectangle<br/>(on every core if it's big)"]
    small -- no --> full["composite everything,<br/>a strip per core"]
    region --> upload["send just that rectangle<br/>to the graphics card"]
    full --> upload2["send the whole canvas"]
    undo["undo / redo a stroke"] --> damage
    structural["add a layer, resize, adjust…"] --> snap["history snapshot:<br/>shares every image it didn't change"]
    snap --> full
    autosave["autosave"] --> queue["autosave thread:<br/>writes and clears, in order"]
```

**Only what changed is drawn again.** A brush stroke notes the rectangle it touched each frame, and only that part of the canvas is composited and sent to the graphics card: about 9 KB a frame while drawing on a 2048×2048 canvas. Undoing or redoing a stroke does the same with the stroke's rectangle. If more than half the canvas changed (a fill), drawing the whole canvas is quicker, so it does that instead.

**Big jobs use every core.** Compositing the whole canvas splits it into strips, one per core. Exports work on several frames at once: each GIF frame's colours are chosen and compressed in parallel, sheet and APNG frames are composited in parallel, and WebP frames are encoded in parallel. The frames are always written in order. Opening a `.pxf` decodes its images in parallel.

**Undo shares pixels.** A structural step (add a layer, resize, an adjustment) keeps a snapshot of the document before and after. Snapshots share every image they didn't change with each other and with the open document, so a snapshot of a 130 MB document that only added a layer costs a few kilobytes. The undo history has a memory budget (256 MB). It counts only the memory the history keeps that the document doesn't, so big documents keep their undo steps.

**Autosaves happen in the background.** Compressing a big document takes about a second. The autosave thread does it while you keep drawing. Writes and clears (after you save, or close a tab) wait in one queue, so a clear can't overtake a write and leave a stale autosave behind. Quitting waits for the queue to finish.

**The blend is exact and cheap.** Layers mix with integer maths that rounds exactly as Aseprite does. Solid paint at full opacity skips the maths, and the per-channel division is a multiplication by a precomputed reciprocal. A test checks all 33 million possible cases give the same answer as dividing, and the blend tests still match Aseprite's own renders of every blend mode.

```text
composite(frame):
    layers = the visible art layers, with their opacities
    split the canvas into one strip per core (one strip if it's small)
    on each core, for its strip:
        out = clear
        for each layer, bottom to top:
            for each pixel: out = blend(out, layer pixel, opacity)

blend(dst, src, opacity):
    if dst is clear:                 return src, its alpha × opacity
    if src is clear:                 return dst
    if src is solid and opacity is full: return src
    sa = src alpha × opacity;  ra = sa + dst alpha − dst alpha × sa
    each channel: dst + (src − dst) × sa ÷ ra       // ÷ ra as × reciprocal[ra]

change an image (copy on write):
    if a snapshot shares it: copy it first, then change the copy

history budget:
    seen = the open document's images
    total = for each step's snapshots, every image not in seen (then add it)
    while total > budget and there's more than one step: drop the oldest
```

## Measure it yourself

The numbers above come from a test that drives the real editor, frame by frame and with no window, on generated documents:

```bash
cargo test --release perf -- --ignored --nocapture --test-threads 1
```

It prints a line for each case. Set `PF_PERF_OUT=table.md` to also write them as a Markdown table.

## Tips for big work

- **Fewer, merged layers** composite faster. Merge layers you've finished with (**Merge down**), or hide those you aren't looking at: hidden layers cost nothing.
- **Groups and blend modes** composite pixel by pixel through the layer tree, which is slower than plain layers. Use them where you need them.
- **Onion skin** composites two more frames for each redraw. Turn it off when you don't need it.
- **Lighting preview** and drawing on a **normal-map layer** redraw the whole canvas for every change. Turn the preview off while you paint a big canvas.
- Saving in the **text layout** (for git) writes a much bigger, slower file than the packed one on canvases this size. Keep big paintings packed.
