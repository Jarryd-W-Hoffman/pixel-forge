# Preferences, shortcuts and pen pressure

Make Pixel Forge work your way: how often it autosaves, how much undo it keeps, how the canvas looks, what the mouse wheel does, how your pen's pressure changes the brush, and **every keyboard shortcut**.

Open it with **File → Preferences…** or <kbd>Ctrl</kbd>+<kbd>,</kbd>. Changes take effect at once and are remembered: there's no Apply button. **Done** (or <kbd>Esc</kbd>) closes it.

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

### Theme

**Dark** (the default), **Light**, or **Custom**: start from a dark or light base and pick four colours: **Panels** (panels, menus and windows), **Background** (behind the canvas, and inside text boxes and sliders), **Text** and **Accent** (selections, the current tool and frame, pressed buttons). Hover and pressed colours are mixed from those. **Reset colours** goes back to the custom theme's own blue-grey and orange.

![The light theme: pale grey panels, a light checkerboard and a mid-grey backdrop behind the canvas.](images/light-theme.png)

### Language

The menus, the panels' buttons and headings, and Preferences can show in **Deutsch**, **Español** or **Français**. Anything not translated yet stays in English: hover a language in the list to see how much is covered. Translations are JSON files in [`assets/lang`](../../assets/lang), mapping the English text to the translation:

```json
{ "File": "Datei", "Save as…": "Speichern unter…" }
```

To add a language, copy one, translate the values, and add it to `LANGUAGES` in [`src/i18n.rs`](../../src/i18n.rs). Tests check that every language has every phrase, and that every phrase is still in the interface.

### Layout

| Setting | Moves |
| --- | --- |
| **Tools on the right** | The tool strip to the right edge |
| **Side panel on the left** | The colour, tile, lighting and tool options panel to the left |
| **Timeline at the top** | The timeline above the canvas |
| **Side panel** order | The side panel's sections, top to bottom: **Up** and **Down** move one |

Press <kbd>Tab</kbd> (or **View → Hide panels**) to hide the timeline, tool strip and side panel for more room to draw, and again to bring them back. The menus, tabs and status bar stay.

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
