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

## The script editor

**Scripts → Script editor…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>J</kbd>) is where you write scripts, without another program. Write, press <kbd>Ctrl</kbd>+<kbd>Enter</kbd>, watch the sprite change, adjust, run again.

![The script editor beside the canvas: highlighted code with line numbers on the left, the Stripes script's two params as a slider and a colour button on the right above the reference, and the console below showing what it printed. The potion on the canvas has the stripes painted over it.](images/script-editor.png)

| Part | What it does |
| --- | --- |
| **New** | Start from a template: **Empty**, **Change every pixel** (a filter that respects the selection), **Draw a pattern** (on a new layer), **Make frames** or **Plugin** |
| **Open** | Your scripts, the examples (as a copy, to save under your own name), or any `.rhai` file |
| **Save**, <kbd>Ctrl</kbd>+<kbd>S</kbd> while typing | Into your scripts folder, so it's in the Scripts menu straight away. A new script asks for a file name first, from its `// name:` |
| **Run**, <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Run it on the sprite as one undo step, with the params as set on the right |
| **Keep each run** | Off (the default), running again first undoes your last run, so you can tweak and rerun without the effects piling up. On, each run adds to the last |
| **As if** | For a plugin: the value `event` has when you run it here |
| **Params** | The script's `// param:` lines as controls, updated as you type them |
| **Reference** | Everything a script can use, with a search. Click one to insert it at the cursor |
| **Console** | What the script printed, and problems: header lines it can't read and syntax mistakes show as you type, errors when you run it |

The code is coloured as you type: keywords, strings, numbers, comments, the header lines, and the names Pixel Forge gives scripts (`sprite`, `params`, `rgb` …). When a run fails, its line is marked in red and the error says what went wrong:

![A failed run: line 7 is highlighted in red because it calls touches(), which doesn't exist, and the console says Function not found, with a hint to check the spelling or look in the Reference.](images/script-error.png)

What's in the editor is kept, saved or not, so closing it or quitting Pixel Forge doesn't lose your work. Right-click a script in the Scripts menu to open it in the editor.

```text
run in the editor:
    if "Keep each run" is off and the last undo step is our last run:
        undo it
    run the script on the document (one undo step, "Script: name")
    console = what it printed, then "changed the sprite" or the error
    mark the error's line, if it has one
```

## Run a script

The **Scripts** menu has:

- **Script editor…**: write and test scripts (above).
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

## Ask for settings: params

A script can ask for settings before it runs. List them under the name, one `param:` line each:

```rhai
// name: Drop shadow
// about: Adds a "Shadow" layer with a copy of the art, moved and tinted.
// param: dx int -8..8 = 1 ; Across
// param: dy int -8..8 = 1 ; Down
// param: shade colour = #00000060 ; Colour
// param: frames choice this|all = all ; Frames
```

Running it opens a dialog with a control for each one, filled in with the values you chose last time:

![The Drop shadow script's dialog: Across and Down sliders, a colour button and a Frames list, with Run, Defaults and Cancel.](images/script-params.png)

The script reads them from `params`, by name: `params.dx`, `params.shade`. Each line is `name kind [range or choices] = default ; label`:

| Kind | Control | In the script | Example |
| --- | --- | --- | --- |
| `int` | A slider (or a number box for a wide range) | A whole number | `size int 1..16 = 4` |
| `number` | A slider | A decimal | `strength number 0..1 = 0.5` |
| `bool` | A checkbox | `true` or `false` | `outline bool = yes` |
| `colour` | A colour button | A colour (`#rrggbb`, `#rrggbbaa` or `0xRRGGBBAA`) | `ink colour = #3a78d0` |
| `choice` | A list | The chosen word, as a string | `side choice left\|right = left` |
| `text` | A text box | A string | `title text = "Hero"` |

The range, default and label are all optional. A default outside the range is pulled inside it, and a missing default is 0, false, black, the first choice or empty. A line Pixel Forge can't read is shown in the dialog with the reason, and the script runs without that param.

**Repeat last script** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd>) runs it again with the same values, without asking.

## Plugins: scripts that run by themselves

Add an `on:` line and a script in your scripts folder becomes a **plugin**: instead of waiting in the menu, it runs whenever one of its events happens.

```rhai
// name: Hold new frames
// about: Gives each new frame twice the duration of the one before it.
// on: new-frame

let f = sprite.frame;
if f > 0 {
    sprite.set_duration(f, sprite.duration(f - 1) * 2);
}
```

| Event | Runs |
| --- | --- |
| `open` | After a file is opened |
| `save` | Just before a file is saved, so what the plugin changes is saved too |
| `draw` | After each change made with a drawing tool |
| `new-frame` | After a frame is added or duplicated |
| `new-layer` | After a layer is added |

List several with commas: `// on: open, save`. The script can check which one it's running for in `event` (an empty string when you run it from the menu). Plugins run with their params' defaults, or the values you last chose for them.

- **Scripts → Plugins** lists your plugins. Untick one to switch it off (remembered between sessions). Plugins aren't listed with the other scripts.
- What a plugin changes is its own undo step. The last line it prints shows in the status bar.
- A plugin that fails shows its error once and is switched off until you tick it again, so a broken `draw` plugin can't interrupt every stroke.
- Plugins' own changes don't set off more events.

```text
on an event:
    for each plugin listed for it, and switched on:
        run it on a copy, with event = the event's name
        if it failed:    show the error, switch it off
        else if changed: document = copy, as one undo step
```

Two plugins to start from are in [`scripts/examples/plugins`](../../scripts/examples/plugins): **Count colours on save** (warns when the sprite uses more colours than you allow) and **Hold new frames**. Copy them into your scripts folder.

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
| `sprite.duration(frame)` | How long a frame shows, in milliseconds |
| `sprite.set_duration(frame, ms)` | Set it (10 to 10,000) |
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
| **Drop shadow** | Adds a Shadow layer with a tinted copy of the art, moved as far as you choose, in this frame or all of them |
| **Grayscale** | Turns every layer of the current frame grey, keeping how light each colour looks |
| **Checkerboard** | Fills the empty pixels with an 8×8 checkerboard of the first two palette colours |
| **Palette report** | Prints the colours the current frame uses, most used first |
| **Noise** | Nudges pixels' brightness up and down at random, as strongly and as often as you choose, with a seed so it's repeatable |

Their source is in [`scripts/examples`](../../scripts/examples).

## From the command line

Run a script on a file without opening a window, for build scripts and asset pipelines:

```sh
pixel-forge --script outline.rhai hero.pxf                 # saves back into hero.pxf
pixel-forge --script grayscale.rhai hero.aseprite -o grey.png
```

Give params with `--param NAME=VALUE` (as many as you need), in the same form as the defaults. The rest take their defaults:

```sh
pixel-forge --script drop-shadow.rhai hero.pxf --param dx=2 --param shade=#20104080
```

A param the script doesn't have, or a value that doesn't fit, stops with an error before anything runs.

What the script prints goes to the terminal. If it fails, the error goes to the terminal, nothing is written, and Pixel Forge exits with status 1. The output can be a `.pxf` project, or a `.png` of the first frame. Without `-o`, only `.pxf` files are saved back in place.

## Safe to run

Scripts can't read or write files, use the network or run programs: all they can reach is the `sprite`. A script that runs too long (500 million steps, roughly half a minute) is stopped with an error, so a mistake like an endless loop can't hang Pixel Forge for good. While a script runs, the window waits for it. A pixel-by-pixel script on a big canvas can take a few seconds.

## Learn Rhai

Rhai has `let` variables, `if` / `else`, `for x in 0..n` loops, `while`, `loop` and `break`, functions (`fn shade(c) { … }`), arrays (`[1, 2, 3]`) and maps (`#{ name: "x" }`), and backtick strings with `${…}` in them. The [Rhai book](https://rhai.rs/book/) covers it all. A few things that differ from other languages:

- Whole numbers and decimals don't mix: `x / 2` is whole-number division, and `x.to_float()` converts.
- Every statement ends with `;`, except the last one in a block.
- Variables are declared with `let` before they're used.
