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
