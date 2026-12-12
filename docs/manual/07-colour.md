# Colour

You always have two colours to hand, a **primary** and a **secondary**, plus the document's palette to pick them from. This chapter also covers the palette tools that make pixel art quicker: **shading along a ramp**, **replace colour**, **indexed mode** (palette swaps), **palette files** and **Lospec palettes**. For dithered gradients, see [Fills and shapes → Gradient](05-fills-and-shapes.md#gradient).

![The eyedropper tool: the primary colour has just been picked from the potion's glowing liquid.](images/eyedropper.png)

## How it works

```mermaid
flowchart LR
    Pal["Palette swatch"] -- "left click" --> Pri["Primary"]
    Pal -- "right click" --> Sec["Secondary"]
    Pal -- "Shift+click" --> Ramp["Ramp<br/>(shading, gradients)"]
    Pal -- "double-click" --> Edit["Edit colour"]
    Can["Canvas pixel"] -- "eyedropper / Alt+click" --> Pri
    Can -- "eyedropper right click" --> Sec
    Pri <-- "X / swap" --> Sec
    Pri -- "left button" --> Draw["Pencil, fill, shapes"]
    Sec -- "right button" --> Draw
```

Colours are stored as **RGBA**, 8 bits per channel and not premultiplied. A colour with alpha below 255 is partly transparent. Drawing tools *replace* pixels with it, so you get exactly that colour in the file.

The **palette belongs to the document**: it's saved in the `.pxf`, and changing it is a step you can undo. A new canvas starts with the palette you were using.

## Primary and secondary

- The two boxes under **Colour** are the primary (left) and secondary (right). Click either to open a colour picker, with an alpha slider for transparency.
- **Swap** them with the **swap** button or <kbd>X</kbd>.
- The secondary starts out **transparent**, so right-dragging with the pencil works as a quick eraser until you choose another secondary.

## The palette

The palette starts with 32 colours: a grey ramp, then ramps of warm, green, blue and purple tones that suit sprites and tiles.

| On a swatch | Does |
| --- | --- |
| **Click** | Primary colour (it gets a white outline) |
| **Right click** | Secondary colour |
| **Shift+click** | Picks a **ramp**: every colour from the primary's swatch (or the last ramp start) to this one. A bar marks it, and **clear** under the palette drops it |
| **Double-click** | Edit the colour: red, green and blue sliders and a hex field, with the old and new colours side by side. **Remove** takes it out of the palette |
| **Hover** | Its hex value and index |

**Image → Palette** has the rest:

| Item | Does |
| --- | --- |
| **Add primary colour** | Adds your primary colour to the end (if it isn't there already; up to 256) |
| **Remove primary colour** | Removes the swatch matching your primary colour |
| **Load palette…** | Replaces the palette from a file: `.hex`, `.gpl`, `.pal` or a palette image |
| **Download from Lospec…** | Fetches any palette from [lospec.com](https://lospec.com/palette-list) |
| **Save palette…** | Saves it as `.gpl` (GIMP, Aseprite, Krita) or `.hex` |
| **Reset to default** | Back to the 32 starter colours |

### Palette files

| Format | What it is |
| --- | --- |
| `.hex` | Plain text, one `RRGGBB` per line. Blank lines, a leading `#` and `;` comments are ignored |
| `.gpl` | GIMP palette: a `GIMP Palette` header, then `R G B` (0–255) per line, with an optional name. Aseprite, Krita and Inkscape read and write it |
| `.pal` | JASC palette, from Paint Shop Pro: `JASC-PAL`, a version line, the colour count, then `R G B` lines |
| `.png` / `.gif` | Each distinct colour in reading order (up to 256), as in Lospec's "PNG 1×" download |

```text
parse_gpl(text):
    first line must be "GIMP Palette"
    skip blank lines, "# comments" and "Name:" / "Columns:" headers
    every other line: the first three numbers are R G B (0–255)
```

## Lospec palettes

[Lospec](https://lospec.com/palette-list) hosts thousands of palettes made for pixel art. **Image → Palette → Download from Lospec…** fetches one directly:

![The Download a Lospec palette dialog with "endesga-32" typed in.](images/lospec-dialog.png)

1. Type the palette's name (`Endesga 32`), its slug (`endesga-32`), or paste the link to its page.
2. Press **Download**. It runs in the background; the dialog closes when the palette arrives, and the status bar says its name and author.

If there's no such palette, or you're offline, the dialog says so and you can try again. Downloading is the only time Pixel Forge goes online, and only when you press **Download**. It asks `lospec.com/palette-list/SLUG.json` and sends nothing else.

```text
lospec_slug(input):
    take the part after "/palette-list/" if it's a link
    drop a ".json" or ".hex" ending
    lower case; spaces and "_" become "-"; keep only a–z, 0–9 and "-"
```

### Palette from an image

**Palette → From image…** takes a palette from any picture: a photo, a painting, concept art or a screenshot of a game whose look you like. Drag **Colours** to choose how many (2 to 64) and the swatches update as you go; then **Use as palette** or **Add to palette**.

![Palette from image over the apple tree: a sunset picture gives twelve colours, from warm oranges and a pale yellow sun to deep blues and purples.](images/palette-from-image.png)

It finds the colours the same way as [Reduce colours](#reduce-colours): median cut over every colour in the picture, weighted by how much of it uses each, then a few rounds of k-means to settle each colour in the middle of its group. A big picture is sampled on a grid (about 250,000 pixels), which barely changes the result and keeps the slider quick. Mostly see-through pixels are left out.

## Shading

The pencil's **Shading** ink doesn't paint a colour. It moves each pixel one step along a **ramp** of palette colours: a left click goes one step forward to the ramp's next colour, a right click one step back. Ramps usually run dark to light, so left usually lightens and right darkens. With a ramp running dark to light, that's highlight and shadow at the stroke of a brush, always in your palette's colours.

![Shading the potion: the purple ramp is picked (bars under four swatches), a right-click stroke has darkened the right side by one step, and a left-click stroke lightened the top left.](images/shading.png)

1. **Shift+click** the first and last swatches of a ramp (the bar marks it), or leave it to shade along [every ramp in the palette](#every-ramp-at-once).
2. Choose the **Pencil**, and under **Ink** pick **Shading**.
3. **Left-drag** to step pixels forward (lighter, for a dark-to-light ramp), **right-drag** to step back.

Pixels whose colour isn't in the ramp are left alone, so you can shade across outlines and highlights without touching them. Each pixel moves **at most one step per stroke**, however many times you go over it. To go two steps, make two strokes.

```text
shade_at(pixel, step):                    // step = +1 left button, −1 right
    i = position of before_stroke[pixel] in ramp
    if none: leave it                        // not a ramp colour
    pixel = ramp[clamp(i + step, 0, len(ramp) − 1)]
```

Reading the colour from *before the stroke* is what keeps it to one step, and it also makes pixel-perfect corner removal and mirroring work as with the normal pencil.

### Every ramp at once

With no range Shift+clicked, the Shading ink finds the ramps already in your palette and steps each pixel along **its own** ramp. One stroke across a green leaf and a red apple shades both, each in its own colours. The pencil's options list the ramps it found. **Use every ramp** goes back to this after you've picked a range.

![The Shading ink with no range picked: the pencil's options read "Every ramp in the palette: 5 found" and show them as strips: the greys, the reds running to yellow, the greens, the blues and the purples of the default palette.](images/shading-ramps.png)

A ramp is a row of neighbouring swatches, the way palettes are laid out. Each step goes the same way in lightness, by 2% to 40%, and the hue drifts by 45° or less. Hue-shifted ramps, which drift from red through orange to yellow, still count as one ramp. Ramps laid out light to dark work too. If the palette has none, the whole palette is one ramp, as before.

```text
find_ramps(palette):
    for each swatch not already in a ramp, start a run:
        add the next swatch while it's opaque, steps 2–40% lightness
        the same way as the run so far, and is within 45° of hue
        (or both are nearly grey)
        keep the run if it has 3 or more swatches (turned dark to light)
```

### Ramp generator

**Image → Palette → New ramp…** builds a ramp from one colour (the primary, to start with) and adds it to the end of the palette. It also becomes the [shading](#shading) ramp, so you can paint with it straight away.

![The New ramp dialog: six greens from dark to light, turning toward blue in the shadows and yellow in the highlights.](images/ramp-dialog.png)

- **Colours:** 2 to 16, darkest first, with the base in the middle.
- **Hue shift:** how far the hue turns across the ramp. Shadows turn toward blue and highlights toward yellow, the way light looks in real scenes, so the ramp reads richer than plain dark-to-light. 0° keeps one hue.
- **Light spread:** how close the ends get to black and white.
- **Saturation at ends:** usually a little less colour at the ends, so the darkest shade isn't muddy and the lightest isn't neon.

```text
ramp(base, n, shift, spread, sat):
    h, s, l = hsl(base)
    for i in 0 … n−1:
        t  = i / (n − 1) × 2 − 1                       # −1 dark … +1 light
        l′ = t ≥ 0 ? l + t·spread·(1 − l) : l + t·spread·l
        h′ = h turned by |t| × shift/2 toward (t ≥ 0 ? 60° yellow : 240° blue)
             (never past it)
        s′ = s × (1 + |t| × sat)
        colour i = rgb(h′, s′, l′)
```

Adding the ramp is one undo step.

## Adjustments

**Image → Adjustments** changes the colours of your art:

| Adjustment | Does |
| --- | --- |
| **Hue / saturation…** | Turns the hue round the colour wheel, and moves saturation and lightness toward full or none |
| **Brightness / contrast…** | Lighter or darker; more or less difference between light and dark |
| **Curves…** | Remaps each value through a curve you shape: for all of RGB, or one channel (red, green, blue or alpha) |
| **Invert colours** | Turns each colour into its opposite, at once (no dialog) |
| **Hue-shift shading…** | Shadows cooler, highlights warmer: see [below](#hue-shift-shading) |

![The Curves dialog with an S-shaped curve: darks darker, lights lighter, applying to everything.](images/curves-dialog.png)

The canvas previews the change as you drag. **Apply** makes it one undo step; **Cancel** puts everything back. Clear pixels are never changed, and the alpha of the rest is kept (except by an alpha curve).

**Apply to** chooses what changes:

- **This cel** (inside the selection, if there is one), **This layer, every frame**, or **Everything**.
- **The palette:** the palette's colours change, and so does every pixel painted with one of them. In [indexed mode](#indexed-mode) this is the one to use: it changes the colours themselves, while adjusting pixels snaps each result back to the nearest palette colour.

In **Curves**, drag a point to move it, click the line to add one, and right-click a point to remove it. The ends stay at the left and right edges. The line between the points is a smooth curve that never overshoots them (a monotone cubic), so a rising curve never dips:

```text
curve through points p0 … pn (sorted by input):
    slope of each segment: d_i = (y_{i+1} − y_i) / (x_{i+1} − x_i)
    tangent at each point: average of the segments beside it,
        or 0 at a peak or valley
    shrink tangents where they'd overshoot (Fritsch–Carlson)
    between points: cubic Hermite with those tangents → 256-entry table
```

### Hue-shift shading

Art shaded with a plain dark-to-light ramp can look flat and grey. Pixel artists turn the hue as they shade: shadows lean toward blue, highlights toward yellow. **Image → Adjustments → Hue-shift shading…** does that to art you've already drawn, on the current layer.

![The Hue-shift shading dialog over a green ball and a red ball shaded with plain ramps. At a strength of 50°, the After preview shows the green's shadows turned teal and its highlight yellow-green, and the red's shadows toward purple and its highlight toward orange.](images/hue-shift-dialog.png)

- **Strength:** how far the hue turns at the darkest and lightest colours (half of it each way).
- **Keep to the palette:** snap each new colour to the nearest palette colour. Use this in [indexed mode](#indexed-mode) or with a fixed palette.
- **Frames:** this frame, the selected frames or all frames, still one undo step.

Greys and clear pixels stay as they are, and every colour keeps its lightness. What counts as dark or light is measured against the art's own middle lightness on the current frame, so every frame shifts alike.

```text
mid = average lightness of the art's coloured pixels
for each colour (h, s, l):
    t = clamp((l − mid) / 0.5, −1, 1)                  # −1 darkest … +1 lightest
    h′ = h turned by |t| × strength/2 toward (t > 0 ? 60° yellow : 240° blue)
         (never past it)
    colour = rgb(h′, s, l)          # then the nearest palette colour, if kept
```

## Replace colour

**Edit → Replace colour…** changes one colour to another, everywhere at once.

![The Replace colour dialog: replace the potion's purple with green, in everything.](images/replace-dialog.png)

- **Replace** and **With** start as your primary and secondary. **swap** swaps them.
- **Tolerance** also catches colours that close, per channel (0 = exactly that colour).
- **In** chooses where: **This cel** (inside the selection, if there is one), **This layer, every frame**, or **Everything**.

It's one undo step. Replacing a fully transparent colour fills every clear pixel; replacing *with* transparent erases. Linked cels share their pixels, so replacing in one changes its links too.

## Indexed mode

In **indexed mode** every pixel is one of the palette's colours. That's how classic consoles and many game engines treat sprites, and it makes the palette the place to change colours:

- **Editing a palette colour recolours every pixel** that uses it.
- **Loading or downloading a palette swaps colours by position**: what was colour 5 becomes the new colour 5. One sprite, many palettes.
- **Drawing tools paint palette colours.** Pick any colour and the nearest palette colour goes down, so stray colours can't creep in.
- **Removing a colour** moves its pixels to the nearest remaining one.

![Indexed mode: the liquid's palette colour was changed to green and every liquid pixel followed; now the glow colour is being edited.](images/edit-colour.png)

Turn it on with **Image → Colour mode → Indexed…**. The dialog says how many pixels aren't palette colours yet. Those change to the nearest palette colour, either directly or with **ordered dithering**, which mixes two nearby palette colours in a pattern for colours in between. Mostly transparent pixels (alpha below 128) become clear: indexed images have one transparent colour. **Image → Colour mode → RGB** turns it off again, without changing any pixels. Both are undoable, and the mode is saved in the `.pxf`.

```text
to_indexed(doc, dither):
    for each pixel p of the art (not normal-map or reference layers; tiles too):
        if p.alpha < 128:  p = clear;  continue
        if dither: nudge p's R, G, B by (bayer(x, y) − ½) × 48
        p = nearest palette colour to p

nearest(palette, c):                       // "redmean" colour distance
    r̄ = (c.r + q.r) / 2
    distance = (2 + r̄/256)·Δr² + 4·Δg² + (2 + (255 − r̄)/256)·Δb²
    the palette colour q with the smallest distance

palette swap (old → new):
    pixel using old[i]  →  new[i]
    any other pixel     →  nearest(new, pixel)
```

The "redmean" distance weights red, green and blue the way eyes do, which picks a much better match than plain RGB for little extra work.

## Reduce colours

**Image → Reduce colours…** keeps only the best few colours: you choose how many, and Pixel Forge picks the ones that keep the art looking most like itself. They become the palette, and every pixel takes the nearest of them. Use it on an imported painting, photo or mock-up, or to tidy art that has drifted into dozens of near-identical shades.

![Reduce colours: a smoothly shaded ball of 206 colours brought down to 6, previewed on the canvas, with the new six-colour palette shown in the dialog.](images/reduce-dialog.png)

| | |
| --- | --- |
| **Colours** | How many to keep, 2 to 256 (or as many as the art uses) |
| **Dither** | **None**, or **Ordered 4×4** to mix neighbouring colours in a pattern where a smooth blend was |

The canvas shows the result as you change them; **Cancel** puts everything back, and **Reduce** is one undo step. Only the art changes: normal-map and reference layers keep their colours, and a tilemap's tiles change with its cells. In RGB mode pixels keep their transparency; in [indexed mode](#indexed-mode) the result is indexed too.

```text
reduce(art, n):
    count how many pixels use each colour (clear pixels left out)
    if that's n colours or fewer: keep them all
    median cut:
        start with one box holding every colour
        until there are n boxes:
            take the box with the most (spread × pixels)
            split it at the pixel-weighted middle of its widest channel (R, G or B)
        each box's colour: the pixel-weighted average of its colours
    k-means, a few rounds:
        give each colour to its nearest box colour (redmean distance)
        move each box colour to the weighted average of the colours it got
    palette = the box colours, greys first, then by hue, dark to light
    every pixel → its nearest palette colour (dithered if chosen)
```

Median cut finds where the colours are; k-means then settles each palette colour at the middle of the colours it stands for, so a small cluster of bright highlights still gets its own colour instead of being averaged away.

## Colour variants

**Image → Colour variants…** makes the same sprite in other colours: a red team and a blue team, a green slime and a fire slime, potions of health and poison. A variant is a list of swaps, *this colour becomes that one*, kept with the sprite. It's not a copy of the art, so when you redraw the sprite every variant follows.

![The Colour variants dialog: Original, Health and Poison listed on the left with a preview of the poison potion in greens; on the right, each colour the potion uses, and what it becomes in the Poison variant, with Palette and Keep buttons.](images/variants-dialog.png)

- **New**, **Duplicate** and **Delete** manage the list; pick **Original** to see the sprite as drawn. Type a **Name**: it becomes part of the file names (*Blue Team* → `…_blue-team`).
- Every colour the art uses is listed, palette colours first. Click the colour beside **becomes** to pick its new colour, or **Palette** to choose one of the palette's. **Keep** puts a colour back as it was.
- **Shift every hue** turns all the colours round the colour wheel at once (a quick start for team colours), then fine-tune any of them.
- The preview in the dialog, and the canvas behind it, show the chosen variant. **OK** saves the variants with the sprite (one undo step); **Cancel** forgets the changes.
- **Paint it into the art** recolours the sprite itself with the chosen variant, as one undo step.

Variants are saved in the `.pxf` as readable pairs (`["#9a48b0", "#48a040"]`); Aseprite files don't keep them.

**Exporting variants:**

| Where | What you get |
| --- | --- |
| [Sync to game](17-git-and-game-engines.md#sync-to-game) | Every target also writes each variant beside it: `potion.tres`, `potion_health.tres`, `potion_poison.tres` (each with its own sheet) |
| [Live preview](17-git-and-game-engines.md#live-preview-in-a-running-game) | Each variant is sent as its own sprite, `potion_poison`, so a running game updates those too |
| **File → Export animation…** | A **Colours** choice: the original or any variant |
| Command line | `pixel-forge --export --variant poison potion.pxf` writes `potion_poison.png` |

```text
variant(doc, swaps):
    copy = doc
    for each art pixel and tile pixel p (alpha > 0):
        if swaps has p's colour:  p = (the new colour, p's own alpha)
    swap the palette's colours the same way
    each sync target's file name gets _<variant>
```

## The eyedropper

See [Drawing → Eyedropper](04-drawing.md#eyedropper). In short: <kbd>I</kbd> and click, or hold <kbd>Alt</kbd> and click with any drawing tool.

## Checking a colour

Rest the pointer on any pixel: the status bar shows its visible colour as `#rrggbbaa`, and its palette index when it's a palette colour.

## Colour vision

About one man in twelve, and one woman in two hundred, sees colour differently. **View → Colour vision** shows the canvas, and the palette swatches, as they'd see it, so you can check that a red apple still stands out from green leaves and a health bar still reads:

| Option | Who | What happens |
| --- | --- | --- |
| **Protanopia (no red)** | about 1% of men | Reds and greens merge; reds look darker |
| **Deuteranopia (no green)** | about 1% of men, and milder forms in about 5% more | Reds and greens merge |
| **Tritanopia (no blue)** | rare | Blues and greens merge, and yellows and pinks |
| **Greyscale** | anyone, as a value check | Only lightness is left: a good test of whether the shapes read |

![The apple tree as someone with deuteranopia sees it: the red apples and green leaves have become near-identical olive and khaki.](images/colour-vision.png)

It changes only what's shown. Drawing, the eyedropper and the file all use the real colours. The simulation is Machado, Oliveira and Fernandes (2009) at full strength, applied in linear light:

```text
see(colour, vision):
    v = linear(colour.rgb)                  # undo sRGB's curve
    v = M[vision] × v                       # a 3×3 matrix for each kind
    return srgb(v), colour.alpha
greyscale: luminance 0.2126 R + 0.7152 G + 0.0722 B, in linear light
```

## Check palette

**Palette → Check palette…** lists pairs of palette colours that are hard to tell apart, closest first: for anyone (**anyone**), or only for people with a kind of colour blindness (**protan**, **deutan**, **tritan**), or in greyscale (**grey**, so they'd need something besides colour to tell them apart). Click a pair to make them the primary and secondary colours, ready to adjust.

![Check palette over the apple tree: six close pairs, including two near-blacks and two greens anyone would mix up, and the red apples with the leaves, which people with deuteranopia would.](images/palette-check.png)

Closeness is measured in **OKLab**, a colour space built so that distances match how different colours look. **Closer than** sets the limit: 0.02 is about the smallest difference you'd notice side by side, and the default 0.05 finds pairs that are easy to mix up in small sprites. **See the canvas as** switches the colour vision view from here.

```text
for each pair of palette colours (a, b):
    normal = distance(oklab(a), oklab(b))
    confused_by = every vision v where distance(oklab(see(a, v)), oklab(see(b, v))) < limit
    report the pair if normal < limit or confused_by isn't empty
```

## Tips

- **Limit your palette.** A handful of colours per sprite reads better than dozens. Pick the ramp you need and stick to it.
- **Let the ramp generator start a palette:** one ramp per material (skin, foliage, metal) with a little hue shift looks hand-picked.
- **Recolour a finished sprite** with **Hue / saturation** applied to **The palette**: every pixel follows, and nothing is left between colours.
- **Build ramps dark to light**, left to right. Then shading forward lightens and back darkens, and Shift+clicking a row picks a ramp.
- **Palette-swap enemies and power-ups:** draw once in indexed mode, then load another palette with the same number of colours and **Save as** a new file.
- **Check important pairs for colour blindness:** an enemy against the ground, a pickup against grass. If they only differ by red against green, change their lightness too.
- **Try a Lospec palette** for a game jam: a fixed, tested palette keeps art consistent across a team.
