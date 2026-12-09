# Scripting

Scripts are small programs that edit your sprite: effects Pixel Forge doesn't have, chores you'd otherwise do by hand, or reports about your art. They're written in [Rhai](https://rhai.rs), a simple scripting language that looks like JavaScript or Rust, and run inside Pixel Forge, in the window or from the command line.

```rhai
// name: Invert colours
// about: Swaps each colour for its opposite on the current layer.

for y in 0..sprite.height {
    for x in 0..sprite.width {
        if !sprite.selected(x, y) { continue; }
        let c = sprite.get(x, y);
        if alpha(c) == 0 { continue; }
        sprite.set(x, y, rgba(255 - red(c), 255 - green(c), 255 - blue(c), alpha(c)));
    }
}
```

## Run a script

The **Scripts** menu has:

- **Your scripts**: every `.rhai` file in your scripts folder, by name. Rest the pointer on one to see what it does.
- **Examples**: scripts that come with Pixel Forge (see below). Run them as they are, or copy them into your folder as a start.
- **Run script file…**: any `.rhai` file, from anywhere.
- **Open scripts folder**: `~/.config/pixel-forge/scripts` on Linux (`%APPDATA%\pixel-forge\config\scripts` on Windows, `~/Library/Application Support/pixel-forge/scripts` on macOS). It's created if it isn't there yet. New files show up the next time you open the menu.
- **Repeat**, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd>: run the last script again.

A script's changes are **one undo step**. If it prints anything, a window shows what it printed:

![The Palette report example's output: the nine colours of the potion and how many pixels of each.](images/script-output.png)

If it fails, the same window shows the error and its line, and nothing changes.

```text
run_script(script):
    copy = the document                          # the script edits a copy
    run the script, with `sprite` pointing at the copy
    if it failed:          show the error; the document is untouched
    else if copy changed:  document = copy, as one undo step
```

## Name your script

The comment lines at the top of a script give the name and description the menu shows:

```rhai
// name: Drop shadow
// about: Adds a Shadow layer with a soft copy of the art.
```

Without them, the menu uses the file name.

## The `sprite`

Everything a script does goes through one value, `sprite`: the document, as it is when the script starts.

| Property | Means |
| --- | --- |
| `sprite.width`, `sprite.height` | The canvas size |
| `sprite.frames`, `sprite.layers` | How many frames and layers |
| `sprite.frame`, `sprite.layer` | The current frame and layer, counted from 0 (from 0 at the bottom for layers). Set them to work elsewhere |
| `sprite.palette` | The palette, as an array of colours. Set it to an array of 1 to 256 colours |
| `sprite.has_selection` | Whether there's a selection |

| Function | Does |
| --- | --- |
| `sprite.get(x, y)` | The colour of a pixel on the current layer and frame (clear outside the canvas) |
| `sprite.get(x, y, frame, layer)` | The same, anywhere |
| `sprite.set(x, y, colour)` | Paint a pixel on the current layer and frame (outside the canvas: ignored) |
| `sprite.set(x, y, colour, frame, layer)` | The same, anywhere |
| `sprite.pixel(x, y)` | The colour you see: every visible layer of the current frame blended |
| `sprite.fill(colour)` | Fill the whole current cel |
| `sprite.selected(x, y)` | Is this pixel selected? (Always true with no selection.) |
| `sprite.add_layer(name)` | Add a layer on top; returns its number |
| `sprite.add_frame()` | Add an empty frame at the end; returns its number |
| `sprite.layer_name(layer)` | A layer's name |
| `sprite.is_group(layer)` | Whether it's a group. Groups have no pixels of their own, so `get`, `set` and `fill` stop with an error on one |
| `sprite.rename_layer(layer, name)` | Rename a layer |

Scripts can change locked and hidden layers. Painting doesn't stop at the selection either: use `sprite.selected(x, y)` to keep inside it, as the examples do.

## Colours

A colour is a number, `0xRRGGBBAA`: `0xff0000ff` is opaque red, and `CLEAR` (0) is fully transparent.

| Function | Gives |
| --- | --- |
| `rgb(r, g, b)` | An opaque colour (each 0–255) |
| `rgba(r, g, b, a)` | A colour with transparency |
| `colour("#ff8800")`, `colour("#ff880080")` | A colour from hex |
| `red(c)`, `green(c)`, `blue(c)`, `alpha(c)` | One channel, 0–255 |
| `hex(c)` | `"#rrggbbaa"`, for printing |
| `mix(a, b, t)` | `t` of the way from `a` to `b` (0.0–1.0) |

## The examples

| Example | Does |
| --- | --- |
| **Invert colours** | Swaps each colour for its opposite on the current layer, in the selection if any |
| **Drop shadow** | Adds a Shadow layer with a soft copy of the art, one pixel down and right, in every frame |
| **Grayscale** | Turns every layer of the current frame grey, keeping how light each colour looks |
| **Checkerboard** | Fills the empty pixels with an 8×8 checkerboard of the first two palette colours |
| **Palette report** | Prints the colours the current frame uses, most used first |

Their source is in [`scripts/examples`](../../scripts/examples).

## From the command line

Run a script on a file without opening a window, for build scripts and asset pipelines:

```sh
pixel-forge --script outline.rhai hero.pxf                 # saves back into hero.pxf
pixel-forge --script grayscale.rhai hero.aseprite -o grey.png
```

What the script prints goes to the terminal. If it fails, the error goes to the terminal, nothing is written, and Pixel Forge exits with status 1. The output can be a `.pxf` project, or a `.png` of the first frame. Without `-o`, only `.pxf` files are saved back in place.

## Safe to run

Scripts can't read or write files, use the network or run programs: all they can reach is the `sprite`. A script that runs too long (500 million steps, roughly half a minute) is stopped with an error, so a mistake like an endless loop can't hang Pixel Forge for good. While a script runs, the window waits for it. A pixel-by-pixel script on a big canvas can take a few seconds.

## Learn Rhai

Rhai has `let` variables, `if` / `else`, `for x in 0..n` loops, `while`, `loop` and `break`, functions (`fn shade(c) { … }`), arrays (`[1, 2, 3]`) and maps (`#{ name: "x" }`), and backtick strings with `${…}` in them. The [Rhai book](https://rhai.rs/book/) covers it all. A few things that differ from other languages:

- Whole numbers and decimals don't mix: `x / 2` is whole-number division, and `x.to_float()` converts.
- Every statement ends with `;`, except the last one in a block.
- Variables are declared with `let` before they're used.
