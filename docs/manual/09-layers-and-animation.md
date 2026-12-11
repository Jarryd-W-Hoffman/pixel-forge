# Layers and animation

Stack your art on **layers**, so you can change the outline without touching the colours, or hide a sketch. Gather layers into **groups**, and light or shade with **blend modes**. Add **frames** to animate it, mark the parts of the animation with **tags** (walk, attack, idle), link cels that don't change, check your timing in the **preview** window, and [export](11-exporting.md#export-an-animation) a GIF or a sprite sheet with data for your game engine.

![The bouncing ball played through its six frames. The timeline has Ground and Ball layers as rows and six frames as columns, the ground linked through every frame, and Fall, Land and Rise tags above; the highlighted frame moves along as the ball falls, squashes and rises.](images/animation.gif)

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

The canvas shows a frame's cels combined from the bottom layer up. Each cel is blended by its layer's opacity times its own opacity, with the layer's [blend mode](#blend-modes), and hidden layers are skipped. A [group](#groups) is combined on its own first, and the result is blended in like one layer:

```text
composite(frame, layers):
    out = transparent
    for layer in layers, bottom to top:            # a group counts as one
        if not layer.visible: skip it
        if layer is a group:
            src = composite(frame, the layers inside it)
            a = layer.opacity
        else:
            cel = frame.cels[layer]
            src = images[cel.image]
            a = layer.opacity × cel.opacity / 255
        for each pixel i:
            out[i] = blend(out[i], src[i], a, layer.blend_mode)
    return out

blend(dst, src, opacity, Normal):         # "source over", straight alpha
    a = src.alpha × opacity / 255
    out.alpha = a + dst.alpha × (1 − a)
    out.rgb   = dst.rgb + (src.rgb − dst.rgb) × a / out.alpha
```

## The timeline

The timeline runs along the bottom of the window. Drag its top edge to make it taller.

| Part | What it shows |
| --- | --- |
| **Toolbar** | Play, previous and next frame, the **Loop** to play, the current frame's **Duration**, **Onion skin** and **Preview** |
| **Actions** | Buttons for frames (New, Duplicate, Duplicate linked, Delete, Move left, Move right), layers (New, Group, Duplicate, Delete, Up, Down, Merge down), and **New tag** |
| **Tag bar** | A coloured bar over each tag's frames, with its name and loop direction (» forward, « reverse, «» ping-pong) |
| **Frame numbers** | The current frame is bright, and a selected range is highlighted |
| **Layer rows** | Top layer first. Each row has an eye, a padlock, the name (with its blend mode and opacity when they aren't the usual), and one cel per frame. Layers in a group are indented under it |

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
| Change its blend mode | Right-click the name, then **Blend** |
| Add, copy, delete, reorder, merge | The **Layer** buttons, or right-click the name |

You can't paint on a **locked** or **hidden** layer, or on one inside a locked or hidden group. Pixel Forge tells you why in the status bar instead of silently doing nothing.

**Merge down** blends the current layer into the one below, using its layer and cel opacity and its blend mode. Both must be plain layers side by side in the same group. Where the cels on both layers were linked across frames, the merged cels stay linked. **Duplicate** keeps links too: cels linked in the original are linked to each other in the copy.

## Groups

A group gathers layers so you can show, hide, lock, fade, move, copy or delete them together: the character apart from the background, say, or every lighting layer at once.

![A slime in a Character group, with its Shading layer set to Multiply; a Lights group with a Screen glow at 78%; and a folded, hidden Sketches group.](images/groups.png)

| To | Do |
| --- | --- |
| Make an empty group | **Group** in the Layer buttons. It goes above the current layer |
| Put a layer in a new group | Right-click it, **Put in a group** |
| Add a layer inside a group | Select the group and click **New**: the layer goes in at the top |
| Move a layer in or out | **Up** and **Down**. A layer moving up into a group goes in at the bottom; at the top edge of its group it steps out, above it |
| Fold or unfold it | Click the ▸ triangle by its name. Folding hides its rows, not its pixels |
| Take the layers out | Right-click the group, **Ungroup**. The group goes and its layers stay where they were |
| Make it one layer | Right-click the group, **Flatten group**. The result looks exactly the same |

Hiding or locking a group hides or locks everything in it; the eye and padlock of a layer inside show dimmed. A group's opacity and blend mode apply to its layers **as a whole**, the way Aseprite (and Photoshop's "normal" groups) do it. That's different from setting them on each layer: two overlapping layers in a group at 50% show the top one at 50%, not a mix of both.

Groups have no pixels of their own, so you can't paint on one, copy from one, or turn one into a tilemap. Pick a layer inside it.

```text
layers, bottom to top, with a depth each:   0 Background
                                             0 Character  (group)
                                             1   Body
                                             1   Shading
a group is the header, then every layer after it that's deeper
```

Groups can sit inside groups, as deep as you like.

## Blend modes

A layer's **blend mode** decides how its colours mix with what's below it. Normal covers what's below. The others darken, lighten or recolour it, which is handy for shading and lighting on their own layers, kept apart from the base colours.

| Mode | Does | Good for |
| --- | --- | --- |
| **Normal** | Covers what's below | Most layers |
| **Multiply** | Darkens: white leaves it unchanged, black makes black | Shadows, ambient occlusion |
| **Screen** | Lightens: black leaves it unchanged, white makes white | Glows, light |
| **Overlay** | Multiply on dark parts, screen on light ones: more contrast | Colour grading |
| **Darken**, **Lighten** | Keeps the darker (or lighter) of the two, per channel | Masking light or shadow |
| **Colour dodge**, **Colour burn** | Strong lightening or darkening | Bright highlights, deep shadows |
| **Hard light**, **Soft light** | Overlay driven by the top layer, hard or gentle | Rim light, soft shading |
| **Difference**, **Exclusion** | The difference between the two | Checking two layers match |
| **Hue**, **Saturation**, **Colour**, **Luminosity** | Takes that one property from the top layer, the rest from below | Recolouring, desaturating |
| **Addition**, **Subtract**, **Divide** | Plain arithmetic on the channels | Effects |

They're the same 19 modes as Aseprite, and give the same pixels: Pixel Forge's tests open Aseprite's test file for each mode and compare every pixel with Aseprite's own render. To match exactly, the maths is done in whole numbers rounded the way Aseprite rounds:

```text
blend(dst, src, opacity, mode):
    if mode is Normal or dst is clear: return normal(dst, src, opacity)
    mixed = mode(dst.rgb, src.rgb), with src's alpha       # e.g. multiply: d × s / 255
    over  = normal(dst, mixed, opacity)
    plain = normal(dst, src, opacity)
    # where the backdrop is see-through, lean towards plain Normal
    return merge(merge(plain, over, dst.alpha), over, dst.alpha × src.alpha × opacity)
```

## Frames

1. **New** adds a blank frame after the current one, with the same duration.
2. **Duplicate** copies the current frame with its own pixels. This is usually the quickest way to animate: copy, then change what moves.
3. **Duplicate linked** copies the current frame with every cel linked to the original. Use it for held poses, or as a start you'll unlink layer by layer.
4. Click a frame number or a cel, or press <kbd>,</kbd> and <kbd>.</kbd>, to move between frames. <kbd>Shift</kbd>-click a frame number to select a range of frames.
5. **Move left** and **Move right** reorder the current frame. **Delete** removes it.
6. Set **Duration** in milliseconds (10 to 10,000). The frames per second are shown next to it. **All frames** gives every frame the same duration, and **Timing** sets a whole run on a curve (see [Timing curves](#timing-curves)).

Right-clicking a frame number offers the same actions.

## Timing curves

Real motion rarely keeps an even pace: a ball speeds up as it falls, a jump hangs at the top, a punch snaps out and eases back. **Timing** in the timeline sets the durations of a run of frames along a curve instead of one by one.

![The Frame timing dialog over the bouncing ball: frames 1 to 4 from 180 ms down to 50 ms on an ease-in curve, so the fall speeds up. Bars show each frame's duration, 518 ms in all.](images/timing-dialog.png)

1. Select a range of frames (<kbd>Shift</kbd>-click frame numbers), or choose a tag in **Loop**; otherwise every frame is timed.
2. Click **Timing**. Set the **First frame** and **Last frame** durations and a **Curve**: **Linear** changes evenly, **Ease in** stays near the first duration for longer, **Ease out** reaches the last one sooner, **Ease in-out** does both.
3. **Slow down** and **Speed up** fill in a typical pair (one duration three times the other). The bars show each frame's duration as you change things.
4. **Apply**. It's one undo step.

```text
for each frame k of n in the run:
    t = k / (n − 1)                                   # 0 at the first frame, 1 at the last
    duration = first + (last − first) × curve(t)      # the same curves as tweening
```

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

## Move cels

Retiming one part of an animation, such as making an arm swing start two frames later, means moving its cels and not the whole frames.

1. <kbd>Shift</kbd>-click a cel to select every cel between it and the current one: a block of frames × layers, shown highlighted. <kbd>Shift</kbd>-clicking frame numbers selects whole frames, every layer included.
2. **Drag** the block (or any single cel) along the timeline. An outline shows where it will land, and it moves when you let go. Or press <kbd>Alt</kbd>+<kbd>,</kbd> / <kbd>Alt</kbd>+<kbd>.</kbd>, or right-click and choose **Move selected cels left/right**.

The cels the block lands on are replaced, and the frames it leaves are blank on those layers. It stops at the first and last frame. Each move is one undo step, and the selection moves with the cels.

```text
move_cels(layers, from..=to, d):
    for each layer:
        block = cels[from..=to]
        cels[from..=to] = blank
        cels[from+d ..= to+d] = block
```

## Tweening

Tweening fills the frames between two **key frames**: the art moves from where it is in the first to where it is in the last, and the cel opacity fades from one to the other.

![A kite tweened across seven frames with ease in-out. Onion skin shows it speeding up and slowing down, its shadow sliding along the ground, and the Glide tag repeats twice.](images/tween.gif)

1. Draw the first and last key, on frames that are next to each other or with frames between them. Select the layers to tween by <kbd>Shift</kbd>-clicking cels, or just stay on one layer.
2. Click **Tween** in the frame bar, or right-click a cel or frame number and choose **Tween…**.
3. Check the key frames and choose:
   - **Add frames**: blank frames to put between the keys first (3 when the keys are next to each other).
   - **Easing**: **Linear**, **Ease in** (slow to start), **Ease out** (slow to stop) or **Ease in-out**. The little graph shows the curve.
   - **Position** and **Cel opacity**: what to tween.
   - **Switch to the last key halfway**: show the last key's art for the second half, so the art can change shape on the way.

![The Tween cels dialog: key frames 1 to 2, 5 frames to add, ease in-out with its S-shaped curve, and position and cel opacity ticked.](images/tween-dialog.png)

The in-between cels are replaced and the tweened frames are selected, all as one undo step. In added frames, layers you didn't tween are linked to the first key, so backgrounds carry on.

```text
tween(layer, a, b, easing):
    move = centre(bounding box of art in b) − centre(... in a)
    for frame k between a and b:
        t = easing((k − a) / (b − a))
        cel[k] = art of a, shifted by round(move × t)
        cel[k].opacity = opacity(a) + (opacity(b) − opacity(a)) × t

easings:  linear t · ease in t² · ease out 1 − (1 − t)²
          ease in-out 2t² before halfway, 1 − (2 − 2t)²/2 after
```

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

**Repeat** plays the tag that many times (in its loop direction) when the whole animation plays, and in every export of it, before going on. 0 plays it once, straight through. A tag that repeats shows its count on its bar, such as **Glide ×2**. When you loop just that tag, it loops forever. Repeat counts are saved in `.pxf`, Aseprite files and sprite sheet JSON, the same as Aseprite.

Click a tag's bar to edit it again, or to delete it. Tags follow the frames when you add or delete frames: adding a frame inside a tag makes it longer, and a tag whose only frame is deleted goes with it.

```text
sequence(tag):
    frames = tag.from ..= tag.to
    forward:   frames
    reverse:   frames reversed
    ping-pong: frames, then frames reversed without its first and last

all frames, when a tag repeats:
    for each frame f, in order:
        if a tag with repeat n starts at f: play sequence(tag) n times, carry on after it
        else: play f
```

## Animation helpers

Three jobs that are slow by hand. Each is one undo step, in the timeline's right-click menu for a frame and in the [command palette](25-commands-and-focus.md).

### Smear frames

When something moves a long way in one frame, the eye loses it. Animators put a **smear** in between: the shape stretched along its path, or drawn several times along it (**multiples**). Right-click a frame and choose **Smear frame…** to add one between it and the next frame.

![The Smear frame dialog over a ball that jumps from the left of the canvas to the right in one frame. The move is worked out as 35 px right; the preview shows the ball stretched into a long capsule across the middle of the way.](images/smear-dialog.png)

- The **move** is worked out from where the art on the current layer sits in this frame and the next (the middle of its solid pixels). Change it if you like.
- **Smear** stretches the art over the middle half of the move, with the leading edge on top. **Multiples** draws 2 to 5 copies evenly along it.
- The new frame lasts half as long as the one before it. Other layers hold their pose: their cels are linked to this frame's.

![The ball flying across: it rests on the left, a single smeared frame stretches it across the middle, it lands on the right, and on the way back three copies of it sit along the path.](images/smear.gif)

```text
centre(art) = the average position of its solid pixels
move = centre(next frame) − centre(this frame)
smear:     for t from 0.25 to 0.75, a step per pixel: paste the art moved by t × move
multiples: for k in 1 .. copies:  paste the art moved by k / (copies + 1) × move
# later pastes go on top, so the leading copy is in front
```

### Lip sync

Type a line of dialogue and Pixel Forge adds the frames for a character to say it, picking a mouth shape for each sound.

1. Draw the face on one frame, and each **mouth shape** on its own frame on a separate mouth layer. The shapes are the classic animators' set:

   | Shape | For | Looks like |
   | --- | --- | --- |
   | **Rest** | pauses, the end | closed and relaxed |
   | **A** | a, i | wide open |
   | **E** | e, y | open, teeth showing |
   | **O** | o | round |
   | **U** | u, w, q, "oo" | small, pushed forward |
   | **MBP** | m, b, p | lips pressed together |
   | **FV** | f, v, "ph" | top teeth on the lower lip |
   | **L** | l | tongue up behind the teeth |
   | **Etc** | other consonants | slightly open |

2. Tag each mouth frame with its shape's name (A, MBP, Rest…) and the dialog finds them. Or pick the frames in the dialog.
3. Right-click a frame and choose **Lip sync…**. Type what the character says, and set the **Speed** (about 10 to 12 letters a second is ordinary speech) and the frame the **body** comes from.
4. **Add frames**. They go after the last frame, tagged **Lip sync**, ready to play or export.

![The Lip sync dialog over a face: the line "Hello! Welcome to Pixel Forge." at 10 letters a second, each mouth shape matched to the tagged frame 2 to 10, and the result: 27 frames, 3.4 s, starting Etc E L O Rest.](images/lip-sync-dialog.png)

The new frames share cels rather than copying them: every layer is linked to the body frame's cel, and the mouth layer to the mouth shape's. Redraw a mouth shape, and every frame that uses it changes too. A shape you haven't drawn falls back to a close one (Etc, then Rest).

![The face saying "Hello! Welcome to Pixel Forge.": the mouth opens, rounds, shows teeth and closes in time with the words.](images/lip-sync.gif)

```text
mouths(text):
    for each letter, or pair like "oo", "ee", "th", "ph":
        a, i → A    e, y → E    o → O    u, w, q, oo → U
        m, b, p → MBP    f, v, ph → FV    l → L    other letters → Etc
        space → Rest      . , ! ? ; : → Rest held for 3 letters
    the same shape twice in a row: one frame, held longer
    always end on Rest
each frame lasts (letters it covers) × 1000 / speed ms
```

### Lip sync to a sound

Letters a second gives a rough rhythm. With the voice recorded, the timing can come from the recording itself.

1. **File → Import sound…** (or drop a `.wav` file on the window). It appears as a waveform row under the timeline, starting on the current frame, each frame's column showing its slice of the sound. Right-click the name for **Start on this frame** or **Remove sound**.
2. Open **Lip sync…**. **Timing** is now **From the sound**. Pick how many **frames a second** the mouth may change at (12 looks natural).
3. Type the line too, if you can: its shapes are spread over the parts where the voice is sounding, so the words move only while there's sound and the mouth rests in the pauses. Without the line, the shapes come from the loudness alone (louder is wider, hissy sounds show teeth).
4. The strip under the shapes shows the waveform with the planned shapes along it. **Add frames**, and the sound moves to start on the first new frame.

![The Lip sync dialog with a sound loaded: Timing is From the sound at 12 frames a second, and a strip at the bottom shows the waveform of "Hello! Welcome to Pixel Forge." with the planned shapes (Rest, L, O, MBP…) laid along it, rests where the voice pauses.](images/lip-sync-sound-dialog.png)

**Play** plays the sound along with the animation, from the frame you start on. On Linux this uses `paplay`, `pw-play` or `aplay`; on macOS `afplay`; on Windows PowerShell; in the browser, the page itself. Sounds aren't saved in the `.pxf` file. Import the sound again when you reopen the file.

![The timeline after Add frames: a Lip sync tag over frames 11 to 32, and under the cels a row for hello.wav with each frame's slice of the waveform in its column.](images/lip-sync-sound.png)

```text
level(step) = loudness of the step / loudness of the loud parts (95th percentile)
letters = the line's shapes, one per letter, without the rests
for each step (1000 / fps ms):
    level < 0.15 → Rest
    with letters → the strongest shape among the letters this step covers,
                   counting only the steps with sound
                   (MBP > A > O > E > U > FV > L > Etc)
    without      → quiet: Etc · middling: E if hissy, else O · loud: A
the same frame twice in a row: one frame, held longer
```

## Play it back

Choose what to play in **Loop**: **All frames** or one of your tags. With a range of frames selected, **Selected frames** loops just those, handy for polishing a few frames of a long animation; Play and the preview window use it, while Export animation keeps to tags (which have names and directions). Press **Play** (or <kbd>P</kbd>) to loop it on the canvas at its real speed, in its direction. Onion skin is hidden while it plays. Press **Pause**, step to a frame, or start drawing to stop.

Playback keeps real time. If the computer is briefly busy, it skips ahead rather than slowing down:

```text
advance(step, started, now):
    while now − started ≥ duration(sequence[step]):
        started += duration(sequence[step])
        step = (step + 1) mod len(sequence)
    return step, started
```

## The preview window

![The preview window playing the Fall tag at 4×, floating over the editor.](images/preview.gif)

Click **Preview** in the timeline (or **View → Preview window**) to open a small window that plays the chosen loop on its own, while you keep drawing on any frame. It updates as you paint, so you can see a change in motion straight away.

- **Play** / **Pause** controls the preview only.
- **1×**, **2×**, **4×**, **8×** set its zoom. Previewing at 1× or 2× shows how the sprite really looks in a game.
- It follows the **Loop** chosen in the timeline.

## Onion skin

With **Onion skin** on (it is by default), the previous frame shows faintly in red and the next frame in blue, under the current one. They're drawn for reference only: they're never painted or exported.

The two boxes beside it set how many frames to show **before** (−) and **after** (+), up to three each, or none. Each frame further away is fainter, so you can see the arc of a movement and which way it's going.

![The bouncing ball's landing frame with three frames before shown: the ball higher up in each, the farthest the faintest.](images/onion-depth.png)

The first and last frames wrap around, because animations loop: the first frame shows the last one as its "previous".

```text
onion_composite(frame, before, after):
    out = transparent
    for d from max(before, after) down to 1:          # farthest first, so nearer lie over
        strength = 80 × 0.6^(d − 1)                    # 80, 48, 29 out of 255
        for (neighbour, tint) in [(frame − d, red) if d ≤ before, (frame + d, blue) if d ≤ after]:
            if neighbour (wrapping) != frame and isn't shown already:
                for each pixel p of composite(neighbour) that isn't transparent:
                    out = blend(out, ¾ of the way from p to tint, strength)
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
