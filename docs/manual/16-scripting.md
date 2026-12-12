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
| **Open** | Your scripts, the examples (as a copy, to save under your own name), any `.rhai` file, or **Install from a link…** (see [Share and install](#share-and-install-scripts)) |
| **Share** | **Copy script** to paste anywhere, or **Export…** to a file |
| **Save**, <kbd>Ctrl</kbd>+<kbd>S</kbd> while typing | Into your scripts folder, so it's in the Scripts menu straight away. A new script asks for a file name first, from its `// name:` |
| **Run**, <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Run it on the sprite as one undo step, with the params as set on the right |
| **Preview** | On (the default), the canvas shows what the script would do as you edit it and its params. Nothing changes until you press Run |
| **Keep each run** | Off (the default), running again first undoes your last run, so you can tweak and rerun without the effects piling up. On, each run adds to the last |
| **As if** | For a plugin: the value `event` has when you run it here |
| **Params** | The script's `// param:` lines as controls, updated as you type them |
| **Reference** | Everything a script can use, with a search. Click one to insert it at the cursor |
| **Console** | What the script printed, and problems: header lines it can't read and syntax mistakes show as you type, errors when you run it |

The code is coloured as you type: keywords, strings, numbers, comments, the header lines, and the names Pixel Forge gives scripts (`sprite`, `params`, `rgb` …). When a run fails, its line is marked in red and the error says what went wrong:

![A failed run: line 7 is highlighted in red because it calls touches(), which doesn't exist, and the console says Function not found, with a hint to check the spelling or look in the Reference.](images/script-error.png)

### Live preview

With **Preview** on, the script runs on a copy of the sprite a moment after you stop typing or move a param, and the canvas shows the result. The timeline, the layers and the undo history don't change: it's only a picture until you press **Run**. A spinner shows while it's working.

![Previewing the Stripes template: the canvas shows wide pale blue stripes over the potion, while the layers list still has only Layer 1 because nothing has been applied.](images/script-preview.png)

- A script with a mistake shows no preview. The console says why, and the line is marked.
- Drawing on the canvas, or running the script, hides the preview until you next change the script.
- After a run, the preview starts from the sprite as it was before that run, because running again undoes it first (unless **Keep each run** is on). So tweaking a param shows the effect once, not on top of itself.
- Scripts too slow to preview as you type (more than 50 million steps) say so. **Run** still works.

### Suggestions as you type

After `sprite.` the editor lists what a sprite has, and after `params.` the script's params. Otherwise, from two letters on, it suggests the colour functions, `print` and Rhai's keywords. **Up** and **Down** choose, **Enter** or **Tab** takes one (a function comes with its opening bracket), and **Esc** closes the list. There are no suggestions inside comments or strings.

![Typing sprite.fi: a list under the cursor offers fill(colour), fill_rect(x, y, w, h, colour) and fill_ellipse(x, y, w, h, colour), each with what it does.](images/script-complete.png)

The suggestions come from the same list as the **Reference**, which a test checks against everything scripts can call, so neither can miss anything.

### Kept between sessions

What's in the editor is kept, saved or not, so closing it or quitting Pixel Forge doesn't lose your work. Right-click a script in the Scripts menu to open it in the editor.

```text
run in the editor:
    if "Keep each run" is off and the last undo step is our last run:
        undo it
    remember the document as it is now (the preview starts from it)
    run the script on the document (one undo step, "Script: name")
    console = what it printed, then "changed the sprite" or the error
    mark the error's line, if it has one
```

## Share and install scripts

A script is one small text file, so sharing it is easy:

- **Share → Copy script** puts it on the clipboard, to paste into a chat, an issue or a [gist](https://gist.github.com).
- **Share → Export…** saves it as a `.rhai` file anywhere (in the browser, it downloads).

To install someone else's script:

| From | How |
| --- | --- |
| **A link** | **Open → Install from a link…** and paste it. A raw link works, and so do a GitHub file page (`github.com/…/blob/…`) and a gist (`gist.github.com/…`), which are turned into their raw text. Desktop only |
| **A file** | **Open → Open file…**, or drop the `.rhai` file on the window |

Either way, the script **opens in the editor and nothing runs**. A banner says where it came from, so you can read it first:

![An installed plugin from a gist, open in the editor under a banner saying where it came from and that it only runs when you press Run, and that saving installs it.](images/script-install.png)

When you're happy with it, **Save** puts it in your scripts folder, where it appears in the Scripts menu (and a plugin starts running on its events). Scripts can't reach your files or the network, whatever they say (see [Safe to run](#safe-to-run)). Reading one first still tells you what it will do to your sprite.

```text
install(link or file):
    text = download it (at most 256 KB, and it must be text, not a web page)
    open text in the editor as a new script, marked "From <where>"
    # nothing runs; Save installs it into the scripts folder
```

A file already in your scripts folder opens where it is, to edit. Any other file opens as a copy to install.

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
| `sprite.copy_cel(from_frame, from_layer, to_frame, to_layer)` | Copy a cel's pixels to another cel |
| `sprite.delete_frame(frame)` | Delete a frame (not the only one) |
| `sprite.visible(layer)`, `sprite.set_visible(layer, on)` | Whether a layer shows |
| `sprite.opacity(layer)`, `sprite.set_opacity(layer, 0–255)` | A layer's opacity |

### Drawing

These paint on the current layer and frame, like `set`. Anything off the canvas is ignored. Boxes are given by their top-left corner and size.

| Function | Draws |
| --- | --- |
| `sprite.line(x0, y0, x1, y1, colour)` | A line, as the line tool draws it |
| `sprite.rect(x, y, w, h, colour)`, `sprite.fill_rect(…)` | A box's outline, or a filled box |
| `sprite.ellipse(x, y, w, h, colour)`, `sprite.fill_ellipse(…)` | An ellipse in that box, outlined or filled |
| `sprite.flood(x, y, colour)` | Fills the area of one colour around a pixel, like the fill tool |
| `sprite.blend(x, y, colour)` | Lays a see-through colour over a pixel, as the pencil does |
| `sprite.blend_rect(x, y, w, h, colour)` | The same over a box: a shadow, a tint, a dimmed backdrop |

`set`, `fill` and the shapes put the colour in as it is, see-through or not, replacing the pixel. `blend` and `blend_rect` mix it with what's there: `rgba(0, 0, 0, 128)` darkens by half.

### Text

Text in the fonts that come with Pixel Forge (the [Text tool](23-text.md)'s *Plain 5×7* and *Tiny 3×5*):

| | |
| --- | --- |
| `sprite.text(x, y, text, colour)` | Text with its top-left corner at x, y. `\n` starts a new line |
| `sprite.text(x, y, text, colour, options)` | The same, with any of these options |
| `sprite.measure(text)`, `sprite.measure(text, options)` | How big it comes out: `#{w, h}` |

| Option | Means |
| --- | --- |
| `size` | How many times bigger, 1 to 64 (default 1) |
| `font` | `"plain"` (5×7, the default) or `"tiny"` (3×5, capitals) |
| `align` | `"left"` (default), `"centre"` or `"right"`: x is the text's left edge, middle or right edge |
| `spacing`, `line_spacing` | Extra pixels between letters and between lines (default 0 and 1) |

```rhai
// a title with a one-pixel outline and a shadow, centred
let o = #{size: 3, align: "centre"};
let x = sprite.width / 2;
sprite.text(x + 1, 13, "GLOAM", rgb(110, 31, 42), o);            // shadow
for d in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
    sprite.text(x + d[0], 10 + d[1], "GLOAM", rgb(26, 20, 35), o); // outline
}
sprite.text(x, 10, "GLOAM", rgb(244, 197, 66), o);
```

### Selection

| | |
| --- | --- |
| `sprite.selection` | The selection's box as `#{x, y, w, h}`, or `()` with nothing selected |
| `sprite.select(x, y, w, h)` | Select a box. It stays selected after the script (and isn't an undo step) |
| `sprite.select_all()`, `sprite.deselect()` | Select everything, or nothing |

`sprite.selected(x, y)` follows what the script selects.

### Tags and slices

| | |
| --- | --- |
| `sprite.tags` | The [tags](09-layers-and-animation.md), an array of `#{name, from, to}` |
| `sprite.add_tag(name, from, to)` | Tag frames `from` to `to`; returns its number |
| `sprite.slices` | The [slices](19-slices.md), an array of `#{name, x, y, w, h}` |
| `sprite.add_slice(name, x, y, w, h)` | Add a slice; returns its number |

### Tilemaps

On a [tilemap layer](15-tilemaps.md) (the current one), cells are counted in tiles from the top left:

| | |
| --- | --- |
| `sprite.is_tilemap(layer)` | Whether a layer is a tilemap |
| `sprite.tile_width`, `sprite.tile_height` | The tile size |
| `sprite.tile_count` | How many tiles the tileset has; tile 0 is the empty one |
| `sprite.tile(col, row)` | The tile a cell shows, or -1 (outside the map, or pixels that aren't a tile yet) |
| `sprite.set_tile(col, row, tile)` | Show a tile in a cell |

```rhai
// a checkerboard of tiles 1 and 2 across the whole map
let cols = sprite.width / sprite.tile_width;
let rows = sprite.height / sprite.tile_height;
for row in 0..rows {
    for col in 0..cols {
        sprite.set_tile(col, row, 1 + (col + row) % 2);
    }
}
```

Scripts can change locked and hidden layers. Painting doesn't stop at the selection either: use `sprite.selected(x, y)` to keep inside it, as the examples do.

## Use other scripts: import

Helpers you use in many scripts (a palette, a font, how your buttons look) can live in a script of their own. Put it in the same folder and import it by name:

```rhai
import "kit";              // kit.rhai's functions are yours: art(…), sprite.panel(…)
import "kit" as kit;       // or Rhai's usual form: kit::panel(sprite, …)
```

With `import "kit";` a helper written with `this` works as a method on the sprite:

```rhai
// kit.rhai
fn panel(x, y, w, h) {
    this.fill_rect(x, y, w, h, colour("#fbeaa0"));
    this.rect(x, y, w, h, colour("#1a1423"));
}

// title.rhai
import "kit";
sprite.panel(10, 10, 100, 60);
```

A script can import only scripts in **its own folder**, by plain name: `import "kit"` reads `kit.rhai` beside it, and names with `/`, `..` or a drive are refused. Its own folder is the file's folder for a script file and from the command line, and your scripts folder for the Examples and a new, unsaved editor tab. Imported scripts can import others, up to 16 deep. In the browser there are no folders, so scripts there can't import.

```text
run(script):
    for each `import "name";` line (without `as`), and theirs in turn:
        file = the script's folder / name.rhai      # plain names only
        merge file's functions into the script      # the script's own win a clash
    `import "name" as x;` loads the file as module x the same way
```

The [Gloamwick example](../../examples/gloamwick) is built this way: one `kit.rhai` with the palette and the UI pieces, and a script per sprite or screen. Its art goes on to make a playable Godot game in the same folder. `game/sheet.gd` there shows how to turn an exported sheet and its JSON into Godot animations, and `export.sh` shows how to write a BMFont `.fnt` for a font drawn in a script.

Inside your own functions, `sprite` isn't there (pass it in, or write the function with `this` and call it as `sprite.name(…)`), but `CLEAR`, `params` and `event` are.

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
pixel-forge --script title.rhai --new 320x180 -o title.pxf # on a blank canvas
```

`--new WxH` starts from a blank, transparent canvas of that size (up to 4096×4096) instead of a file, and needs `-o`.

Give params with `--param NAME=VALUE` (as many as you need), in the same form as the defaults. The rest take their defaults:

```sh
pixel-forge --script drop-shadow.rhai hero.pxf --param dx=2 --param shade=#20104080
```

A param the script doesn't have, or a value that doesn't fit, stops with an error before anything runs.

What the script prints goes to the terminal. If it fails, the error goes to the terminal, nothing is written, and Pixel Forge exits with status 1. The output can be a `.pxf` project, or a `.png` of the first frame. Without `-o`, only `.pxf` files are saved back in place.

## Safe to run

Scripts can't write files, use the network or run programs, and the only files they can read are other scripts in their own folder, with `import`: all else they can reach is the `sprite`. A script that runs too long (500 million steps, roughly half a minute) is stopped with an error, so a mistake like an endless loop can't hang Pixel Forge for good. While a script runs, the window waits for it. A pixel-by-pixel script on a big canvas can take a few seconds.

## Learn Rhai

Rhai has `let` variables, `if` / `else`, `for x in 0..n` loops, `while`, `loop` and `break`, functions (`fn shade(c) { … }`), arrays (`[1, 2, 3]`) and maps (`#{ name: "x" }`), and backtick strings with `${…}` in them. The [Rhai book](https://rhai.rs/book/) covers it all. A few things that differ from other languages:

- Whole numbers and decimals don't mix: `x / 2` is whole-number division, and `x.to_float()` converts.
- Every statement ends with `;`, except the last one in a block.
- Variables are declared with `let` before they're used.
