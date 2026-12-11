# Preferences, shortcuts and pen pressure

Make Pixel Forge work your way: how often it autosaves, how much undo it keeps, how the canvas looks, what the mouse wheel does, how your pen's pressure changes the brush, and **every keyboard shortcut**.

Open it with **File → Preferences…** or <kbd>Ctrl</kbd>+<kbd>,</kbd>. Changes take effect at once and are remembered: there's no Apply button. **Done** (or <kbd>Esc</kbd>) closes it.

### Using dialogs from the keyboard

Every dialog works without the mouse:

| Key | Does |
| --- | --- |
| <kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd> | Move to the next or previous field, button or checkbox (it wraps round) |
| <kbd>Space</kbd> | Press the focused button, or tick the focused checkbox |
| <kbd>Enter</kbd> | The dialog's main action (**Create**, **OK**, **Export…**) when nothing, or a text field, has the focus. When a button or checkbox has it, Enter presses *that one*: Tab to **Cancel** and Enter cancels |
| <kbd>Esc</kbd> | Cancel and close |

```text
enter pressed in a dialog:
    focused = the widget Tab last moved to (or none)
    if focused is none or a text field:  do the main action
    else:                                 press the focused widget only
```

## General

![The General page of Preferences: autosave, undo memory, pixel grid, transparency, mouse wheel and pen pressure.](images/preferences.png)

| Setting | Does | Default |
| --- | --- | --- |
| **Autosave** | How long after a change your unsaved work is copied for [recovery](02-projects-and-files.md#autosave-and-recovery): 15 seconds to 5 minutes, or **Off** | After a minute |
| **Undo memory** | The most memory each open file's [undo history](10-undo.md) may use, 32 MB to 2 GB. When it's full, the oldest steps are dropped | 256 MB |
| **Pixel grid from** | The zoom at which the [pixel grid](03-canvas.md#the-pixel-grid) appears | 6× |
| **Transparency** | The checkerboard behind transparent pixels: **Dark**, **Light**, or **Plain grey** (no squares) | Dark |
| **Mouse wheel** | **Zooms**, or **Scrolls** the canvas (then <kbd>Ctrl</kbd>+wheel zooms). Scrolling suits touchpads | Zooms |
| **New projects** | Save new projects **Packed** (small) or as **Text**, with pixels as rows for readable [git diffs](17-git-and-game-engines.md#text-projects). Files already saved keep their layout | Packed |
| **Pen pressure** | Pressing harder paints a bigger brush; see below | On, 25% |

**Reset to defaults** puts every general setting back. Shortcuts have their own reset.

## Look and layout

![The Look and layout page: the Dark, Light and Custom themes, the language list, checkboxes for tools on the right, the side panel on the left and the timeline at the top, and the side panel's four sections with Up and Down buttons.](images/prefs-look.png)

### Interface size

Draws the whole interface (menus, panels, dialogs and text) bigger or smaller, from 50% to 300%, for high-resolution screens or across-the-room demos. **Smaller** and **Bigger** step by 10%, **Reset** goes back to 100%. <kbd>Ctrl</kbd>+<kbd>Plus</kbd>, <kbd>Ctrl</kbd>+<kbd>Minus</kbd> and <kbd>Ctrl</kbd>+<kbd>0</kbd> do the same from anywhere, and Preferences follows. The canvas zoom is separate: <kbd>0</kbd> and <kbd>1</kbd>, and the wheel, still zoom the art.

![Preferences at 125%: the same Look and layout page, everything drawn a quarter bigger, with Interface size showing Smaller, 125%, Bigger and Reset.](images/interface-size.png)

### Theme

**Dark** (the default), **Light**, or **Custom**: start from a dark or light base and pick four colours: **Panels** (panels, menus and windows), **Background** (behind the canvas, and inside text boxes and sliders), **Text** and **Accent** (selections, the current tool and frame, pressed buttons). Hover and pressed colours are mixed from those. **Reset colours** goes back to the custom theme's own blue-grey and orange.

![The light theme: pale grey panels, a light checkerboard and a mid-grey backdrop behind the canvas.](images/light-theme.png)

### Language

The whole interface can show in **Deutsch**, **Español** or **Français**: menus, panels, tooltips, every dialog, the status bar's messages, shortcut names and the steps in the [History window](10-undo.md). Your own names (files, layers, tags, slices) and script output stay as you wrote them.

![The Export animation dialog in German: Animation exportieren, with Sprite-Sheet chosen, Dicht packen and Zuschneiden ticked, and the timeline's buttons in German behind it.](images/german-dialog.png)

Translations are JSON files in [`assets/lang`](../../assets/lang), mapping the English text to the translation. Messages with values in them name each value in braces, and a translation can put them in any order; counts have a form for one and a form for many:

```json
{
  "File": "Datei",
  "Couldn't open {file}: {error}": "{file} konnte nicht geöffnet werden: {error}",
  "{n} layer": "{n} Ebene",
  "{n} layers": "{n} Ebenen"
}
```

To add a language, copy one, translate the values, and add it to `LANGUAGES` in [`src/i18n.rs`](../../src/i18n.rs). Tests check that every text the interface asks to translate has a translation with the same `{values}`, and that every translated phrase is still in the interface. Hover a language in the list to see how much of it is covered.

### Layout

| Setting | Moves |
| --- | --- |
| **Tools on the right** | The tool strip to the right edge |
| **Side panel on the left** | The colour, tile, lighting and tool options panel to the left |
| **Timeline at the top** | The timeline above the canvas |
| **Side panel** order | The side panel's sections, top to bottom: **Up** and **Down** move one |

Press <kbd>Tab</kbd> (or **View → Hide panels**) to hide the timeline, tool strip and side panel for more room to draw, and again to bring them back. The menus, tabs and status bar stay. For only the canvas, full screen, use [focus mode](25-commands-and-focus.md#focus-mode) (<kbd>F11</kbd>), and pin the commands you use most to the [quick bar](25-commands-and-focus.md#the-quick-bar).

![A custom theme in German, rearranged: the timeline at the top, the tools on the right, and the side panel on the left with the tool options above the colours.](images/custom-theme.png)

## Shortcuts

Every shortcut in Pixel Forge can be changed, apart from a few that are fixed (listed at the bottom of the page).

![The Shortcuts page: actions grouped under Files and tabs and Editing, each with its keys and Change and Clear buttons. Export PNG is waiting for a new key.](images/shortcuts.png)

1. Open **Preferences → Shortcuts**.
2. Type in **Find** to narrow the list, e.g. `tab` or `brush`.
3. Press **Change** next to an action. It shows *Press a key…*.
4. Press the new key, with any of <kbd>Ctrl</kbd>, <kbd>Shift</kbd> and <kbd>Alt</kbd>. <kbd>Esc</kbd> cancels.

Each key does one thing. If the key you press already belongs to another action, that action loses it, and a note in the status bar says so. Then:

- **Clear** takes an action's shortcut away. It's still in the menus.
- **Reset** (shown once you've changed one) puts back an action's default.
- **Reset all** puts back every default.

Menus and tooltips always show the keys you've chosen.

**Modifiers must match exactly.** <kbd>Ctrl</kbd>+<kbd>Z</kbd> is undo and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> is redo, and holding an extra key never triggers the wrong one:

```text
pressed(binding):
    key binding:  that key went down this frame
                  and Ctrl, Shift and Alt are exactly as the binding says
    text binding: that character was typed (like #, whichever keys make it)

each frame (unless you're typing in a text field):
    for each action:
        if any of its bindings was pressed: do the action
```

The **pixel grid**'s default is the *character* `#`, not a key. Keyboard layouts put `#` in different places (<kbd>Shift</kbd>+<kbd>3</kbd> on a US keyboard, its own key on a UK one), and a typed character works on all of them. Give it a key of your own if you prefer.

### How they're saved

Only the shortcuts you change are saved, in `settings.json`, by stable names:

```json
{
  "keys": {
    "tool.eraser": ["B"],
    "tool.pencil": [],
    "redo": ["Ctrl+Shift+Z", "Ctrl+Y"]
  }
}
```

An empty list means the action has no shortcut. Anything Pixel Forge doesn't recognise is skipped, so a hand-edited file can't stop it starting. New versions can add actions and keep your choices.

## Pen pressure

With a pen that reports pressure, pressing harder paints with a bigger brush, up to the size you've set (<kbd>[</kbd> / <kbd>]</kbd>, up to 32 pixels). The lightest touch paints at the **% at the lightest touch** setting (25% by default), so a size-8 brush goes from 2 pixels to 8.

```text
brush_size():
    if pressure is on and the pen reports a force (0–1):
        lightest = size × minimum% / 100
        return round(lightest + (size − lightest) × force), at least 1
    else:
        return size                              # a mouse paints at full size
```

The brush outline under the pointer follows the pressure, so you can see the size you're about to paint.

Pixel Forge reads pressure from **touch events**. Systems that report pen pressure that way include Windows with a Windows Ink pen, and touch screens that sense force. Many drawing tablets on Linux and macOS act as a mouse instead: they still draw, at the full brush size. Turn **Pen pressure** off to always paint at full size.

## Where preferences are kept

Everything on this page lives in `settings.json`, beside your recent files: `~/.config/pixel-forge/` on Linux, `%APPDATA%` on Windows, `~/Library/Application Support` on macOS. Delete the file to start over with the defaults.
