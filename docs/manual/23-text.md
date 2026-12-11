# Text

Type straight onto the canvas with the **Text** tool (<kbd>T</kbd>), in a pixel font or any font file you have. Text is drawn with hard pixel edges, never blurred, so it fits in with the rest of the art.

![The Text tool on a 64×40 sign: "Pixel Forge" in Plain 5×7, centred, cream on a wooden board. The Text box beside the canvas holds the two lines being typed, and the tool options on the right show the font, size, spacing and alignment.](images/text.png)

## Type some text

1. Pick the **Text** tool (<kbd>T</kbd>, the **T** at the bottom of the tool strip) and the colour to write in as your primary colour.
2. **Click the canvas** where the text should start (its top-left corner). A **Text** box opens beside it.
3. **Type.** The text appears on the canvas as you type, in the current font. <kbd>Enter</kbd> starts a new line.
4. Click **Done** (or press <kbd>Ctrl</kbd>+<kbd>Enter</kbd>). The text stays floating, like a paste, and the tool changes to **Select**. **Drag it into place**, or nudge it with the arrow keys.
5. Press <kbd>Enter</kbd>, or pick another tool, to put it down. The whole piece of text is one undo step.

**Cancel** (or <kbd>Esc</kbd>) in the Text box takes the text away and leaves the layer as it was. Clicking somewhere else on the canvas with the Text tool puts the current text down and starts new text there.

Text is drawn on the current layer, so it's worth giving it a layer of its own: you can then move it, recolour it or outline it (**Image → Outline**) without touching the art underneath.

## Fonts

| Font | Size | What it's for |
| --- | --- | --- |
| **Plain 5×7** (built in) | 1× to 16× | Readable everyday text: capitals 5×7, lower case with ascenders and descenders, digits and punctuation |
| **Tiny 3×5** (built in) | 1× to 16× | The smallest legible text: capitals, digits and punctuation (lower case is drawn as capitals) |
| `.bdf` bitmap fonts | 1× to 16× | The usual format for pixel fonts: each letter is a grid of pixels |
| `.ttf` and `.otf` outline fonts | 4 to 200 px | Any font on your computer, at a size in pixels |

**Load font…** adds a font file to the list and picks it. On the desktop Pixel Forge remembers it for next time; in the browser it's kept until you close the page.

Bitmap fonts are drawn at whole multiples of their size (each pixel becomes a 2×2 block at 2×, and so on), so they stay crisp. Outline fonts are drawn at the size you set.

**Tip:** many pixel fonts come as `.ttf` files made from squares. Set the size to the font's design size (often 8, 12 or 16 px; the font's page usually says) and every letter comes out exactly as its designer drew it.

## Options

| Option | What it does |
| --- | --- |
| **Font** | Which font to draw in |
| **Size** | Bitmap fonts: how many times bigger (1×, 2×, …). Outline fonts: pixels per em, about the height of a capital plus a little |
| **Letter spacing** | Extra pixels between letters; negative squeezes them together |
| **Line spacing** | Extra pixels between lines |
| **Left / Centre / Right** | How lines of different widths line up with each other |

Changing any option while you're typing redraws the text straight away.

## How it works

Every font, whatever its kind, ends up as the same thing: a small grid of pixels for each letter (a *glyph*), where to put it, and how far to move along afterwards.

```mermaid
flowchart LR
    builtin["built-in font<br/>rows of # and ."] --> glyph
    bdf[".bdf<br/>hex rows per letter"] --> glyph
    ttf[".ttf / .otf<br/>curves"] -- "fill pixels whose<br/>centre is inside" --> glyph
    glyph["glyph<br/>pixels, offset, advance"] --> layout["lay out lines<br/>spacing, alignment"]
    layout --> float["floating block<br/>in the primary colour"]
    float -- "Enter" --> layer["layer<br/>(one undo step)"]
```

An outline font describes each letter as curves. To turn it into pixels with no blurring, the curves are cut into short straight edges, and each pixel is filled when its **centre** is inside the letter. "Inside" is decided by the *non-zero winding* rule, which is how the holes in letters like **o** and **A** stay clear:

```
for each row of pixels:
    y = the row's centre
    crossings = every edge that crosses y: (x where it crosses, +1 going down or -1 going up)
    sort crossings by x
    winding = 0
    for each pair of neighbouring crossings (a, b):
        winding += a.direction
        if winding != 0:
            fill the pixels whose centre x is between a.x and b.x
```

Laying out the text then places each glyph after the last:

```
pen = 0
for each letter in the line:
    draw its glyph at (pen + glyph.x, line top + glyph.y)
    pen += glyph.advance + letter spacing
line top += line height + line spacing
```

The text is kept as a floating block while you type, so each key press only redraws the block, and nothing reaches the undo history until it's put down.

## Tips

- **Readable small text:** Plain 5×7 at 1× is readable on a 64-pixel-wide sign. For labels on tiny sprites, Tiny 3×5 needs only 4 pixels per letter.
- **Outlined text:** type it on its own layer, put it down, then **Image → Outline** gives it a border in the secondary colour.
- **Shadowed text:** duplicate the text layer, recolour the copy dark, and nudge it one pixel down and right.
