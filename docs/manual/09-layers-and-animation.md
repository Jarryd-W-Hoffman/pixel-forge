# Layers and animation

Stack your art on **layers**, so you can change the outline without touching the colours, or hide a sketch. Add **frames** to animate it, mark the parts of the animation with **tags** (walk, attack, idle), link cels that don't change, check your timing in the **preview** window, and [export](11-exporting.md#export-an-animation) a GIF or a sprite sheet with data for your game engine.

![The bouncing ball in the timeline: Ground and Ball layers as rows, six frames as columns, the ground linked through every frame, and Fall, Land and Rise tags above.](images/animation.png)

## How it fits together

Layers run down the timeline and frames run across it. Where a layer meets a frame is a **cel**: that layer's pixels in that frame. Each cel points at an image, and two cels can point at the **same** image. Those cels are **linked**, so drawing on one changes both.

```mermaid
flowchart LR
    subgraph timeline["Timeline"]
        direction TB
        B1["Ball · 1"] ~~~ G1["Ground · 1"]
        B2["Ball · 2"] ~~~ G2["Ground · 2"]
        B3["Ball · 3"] ~~~ G3["Ground · 3"]
    end
    subgraph images["Images"]
        I0["ground"]
        I1["ball, high"]
        I2["ball, middle"]
        I3["ball, low"]
    end
    G1 --> I0
    G2 --> I0
    G3 --> I0
    B1 --> I1
    B2 --> I2
    B3 --> I3
```

Here the ground is drawn once and linked through every frame, so fixing a pixel of it fixes every frame. The ball has its own image in each frame.

The canvas shows a frame's cels combined from the bottom layer up. Each cel is blended by its layer's opacity times its own opacity, and hidden layers are skipped:

```text
composite(frame):
    out = transparent
    for layer in layers, bottom to top:
        cel = frame.cels[layer]
        if layer.visible:
            a = layer.opacity × cel.opacity / 255
            for each pixel i:
                out[i] = blend(out[i], images[cel.image][i], a)
    return out

blend(dst, src, opacity):                 # "source over", straight alpha
    a = src.alpha × opacity / 255
    out.alpha = a + dst.alpha × (1 − a)
    out.rgb   = (src.rgb × a + dst.rgb × dst.alpha × (1 − a)) / out.alpha
```

## The timeline

The timeline runs along the bottom of the window. Drag its top edge to make it taller.

| Part | What it shows |
| --- | --- |
| **Toolbar** | Play, previous and next frame, the **Loop** to play, the current frame's **Duration**, **Onion skin** and **Preview** |
| **Actions** | Buttons for frames (New, Duplicate, Duplicate linked, Delete, Move left, Move right), layers (New, Duplicate, Delete, Up, Down, Merge down), and **New tag** |
| **Tag bar** | A coloured bar over each tag's frames, with its name and loop direction (» forward, « reverse, «» ping-pong) |
| **Frame numbers** | The current frame is bright, and a selected range is highlighted |
| **Layer rows** | Top layer first. Each row has an eye, a padlock, the name, and one cel per frame |

Each cel is drawn as a dot:

| Dot | Means |
| --- | --- |
| ● filled | The cel has pixels |
| ○ hollow | The cel is empty |
| ●━● joined | The cel is linked to the one before it |
| faint | The cel's opacity is below 100% |
| outlined square | The current cel: the one you paint on |

Rest the pointer on a cel, frame number or tag for details.

## Layers

![The potion on four layers: a locked Background, the Potion, Sparkles at 70% (the current layer) and a hidden Sketch.](images/layers.png)

| To | Do |
| --- | --- |
| Paint on a layer | Click its name, or click any of its cels |
| Show or hide it | Click the 👁 eye |
| Lock or unlock it | Click the 🔒 padlock |
| Rename it | Double-click the name (<kbd>Enter</kbd> keeps it, <kbd>Esc</kbd> cancels) |
| Change its opacity | Right-click the name and drag **layer opacity** |
| Add, copy, delete, reorder, merge | The **Layer** buttons, or right-click the name |

You can't paint on a **locked** or **hidden** layer. Pixel Forge tells you why in the status bar instead of silently doing nothing.

**Merge down** blends the current layer into the one below, using both its layer and cel opacity. Where the cels on both layers were linked across frames, the merged cels stay linked. **Duplicate** keeps links too: cels linked in the original are linked to each other in the copy.

## Frames

1. **New** adds a blank frame after the current one, with the same duration.
2. **Duplicate** copies the current frame with its own pixels. This is usually the quickest way to animate: copy, then change what moves.
3. **Duplicate linked** copies the current frame with every cel linked to the original. Use it for held poses, or as a start you'll unlink layer by layer.
4. Click a frame number or a cel, or press <kbd>,</kbd> and <kbd>.</kbd>, to move between frames. <kbd>Shift</kbd>-click a frame number to select a range of frames.
5. **Move left** and **Move right** reorder the current frame. **Delete** removes it.
6. Set **Duration** in milliseconds (10 to 10,000). The frames per second are shown next to it. **All frames** gives every frame the same duration.

Right-clicking a frame number offers the same actions.

## Cels and links

Right-click a cel for its menu:

- **cel opacity** fades just this cel, such as one frame of a flash or a fade-out, without touching the rest of the layer.
- **Link to previous frame** makes this cel share the previous frame's pixels on the same layer. Its own pixels are discarded, which is one undo step.
- **Unlink** gives the cel its own copy of the pixels, so you can change it alone.

```text
duplicate_frame_linked(f):
    new frame after f, with the same duration
    for each layer: new.cels[layer] = f.cels[layer]        # same image: linked

unlink(f, layer):
    if another cel uses the same image:
        images.push(copy of the image)
        f.cels[layer].image = the copy
```

Images that no cel uses any more are dropped, so deleting frames or relinking cels frees their memory.

## Tags

A tag names a run of frames, such as "walk" or "attack", and says how it loops:

| Loop | Plays | Frames 1–4 play as |
| --- | --- | --- |
| **Forward** | Start to end, then again | 1 2 3 4 · 1 2 3 4 … |
| **Reverse** | End to start, then again | 4 3 2 1 · 4 3 2 1 … |
| **Ping-pong** | There and back, without repeating the ends | 1 2 3 4 3 2 · 1 2 3 4 3 2 … |

![Editing the Rise tag: its name, frames 5 to 6, ping-pong loop and colour.](images/tag-dialog.png)

1. <kbd>Shift</kbd>-click frame numbers to select the frames (or skip this to tag just the current frame).
2. Click **New tag**, or right-click a frame number and choose **New tag**.
3. Name it, check its frames, and pick a loop direction and colour. Press **OK**.

Click a tag's bar to edit it again, or to delete it. Tags follow the frames when you add or delete frames: adding a frame inside a tag makes it longer, and a tag whose only frame is deleted goes with it.

```text
sequence(tag):
    frames = tag.from ..= tag.to
    forward:   frames
    reverse:   frames reversed
    ping-pong: frames, then frames reversed without its first and last
```

## Play it back

Choose what to play in **Loop**: **All frames** or one of your tags. Press **Play** (or <kbd>P</kbd>) to loop it on the canvas at its real speed, in its direction. Onion skin is hidden while it plays. Press **Pause**, step to a frame, or start drawing to stop.

Playback keeps real time. If the computer is briefly busy, it skips ahead rather than slowing down:

```text
advance(step, started, now):
    while now − started ≥ duration(sequence[step]):
        started += duration(sequence[step])
        step = (step + 1) mod len(sequence)
    return step, started
```

## The preview window

![The preview window playing the Fall tag at 4×, floating over the editor.](images/preview.png)

Click **Preview** in the timeline (or **View → Preview window**) to open a small window that plays the chosen loop on its own, while you keep drawing on any frame. It updates as you paint, so you can see a change in motion straight away.

- **Play** / **Pause** controls the preview only.
- **1×**, **2×**, **4×**, **8×** set its zoom. Previewing at 1× or 2× shows how the sprite really looks in a game.
- It follows the **Loop** chosen in the timeline.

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

## What's an undo step

Adding, deleting, moving, duplicating, merging, linking and unlinking (frames, layers and cels), and every tag change, are each one [undo](10-undo.md) step. Visibility, lock, layer and cel opacity, names and durations aren't undo steps, but they do count as unsaved changes.

## Memory

Each image holds every pixel of the canvas: 256×256 pixels is 256 KB. A 256×256 sprite with 10 layers and 50 frames, none linked, is about 128 MB. Linking cels that don't change saves the memory of every copy. Undo history is capped at 256 MB as well as at 200 steps, dropping the oldest steps first.

## Tips

- **Keep the outline on its own layer** above the colours, so you can recolour without redrawing.
- **Draw backgrounds once and link them.** Backgrounds, shadows and anything that holds still belong on a layer whose cels are linked through the animation.
- **Animate with Duplicate**, not New: you only redraw what changes.
- **Tag every action** in a character's sprite (idle, walk, jump), and export with JSON. Game engines read the tags as separate animations.
- **Hold the key poses longer.** Give the landing or impact frame a longer duration than the in-betweens.
