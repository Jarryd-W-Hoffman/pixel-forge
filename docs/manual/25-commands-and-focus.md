# Command palette, quick bar and focus mode

Pixel Forge has well over a hundred commands. Three things help you reach them quickly:

- **The command palette** finds any command as you type its name.
- **The quick bar** keeps the commands you use most one click away.
- **Focus mode** clears everything away but the canvas.

## How it works

Every command lives in one list: the shortcut actions, the menu items, the timeline buttons, your scripts and your recent files. The palette searches it, and the quick bar shows the commands you pin. Each command has a fixed id, such as `menu.palette-check`, so pins and recent commands keep working when you change language or update Pixel Forge.

```mermaid
flowchart LR
    actions["Shortcut actions"] --> list
    menus["Menu items"] --> list
    timeline["Timeline buttons"] --> list
    scripts["Your scripts"] --> list
    recent["Recent files"] --> list
    list["Every command<br/>(id, label, place, shortcut,<br/>can it run now, is it on)"] --> palette["Command palette<br/>Ctrl+K"]
    list --> bar["Quick bar<br/>(pinned ids)"]
    palette -- "click the star" --> bar
```

## The command palette

![The command palette over the apple tree with "pal" typed. Check palette… is first, because it was run recently and is pinned (its star is filled), followed by the other Image › Palette commands. The quick bar above the tabs holds Pencil, Outline…, Check palette…, Colour vision: greyscale and Focus mode.](images/command-palette.png)

1. Press <kbd>Ctrl</kbd>+<kbd>K</kbd> (or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>, or **View → Command palette…**).
2. Type part of a command's name. You don't have to type whole words: `rcol` finds **Replace colour…**, and `adj` finds the four adjustments. You can type the menu it's in too, such as `palette` or `timeline`.
3. Use <kbd>↑</kbd> and <kbd>↓</kbd> to choose, and <kbd>Enter</kbd> to run it. Or click one. <kbd>Esc</kbd>, or a click elsewhere, closes the palette.

Each row shows what the command does, its shortcut if it has one, and where it sits in the menus, so the palette is also a way to learn the shortcuts. Settings that can be on or off, such as the pixel grid, onion skin or a colour vision, show a tick when they're on. Commands that can't run right now (Undo with nothing to undo, Delete frame on the only frame) are greyed out.

With nothing typed, the palette starts with the last eight commands you ran, so running something again is just <kbd>Ctrl</kbd>+<kbd>K</kbd>, <kbd>Enter</kbd>.

How matches are ranked:

```text
score(query, command):
    total = 0
    for each word typed:
        # its letters must appear in order, in the label or in the place
        label = best_alignment(word, command.label)
        anywhere = best_alignment(word, label + place + id) − 10
        if neither matches: no match
        total += the better of the two
    if the label is exactly what was typed: total += 60
    else if the label starts with it:        total += 30
    if it was run lately: total += 40 − 4 × (how many commands ago)
    if it can't run now:  total −= 20
    return total − length(label) / 8    # shorter labels win ties

best_alignment(word, text):
    # every way of placing the letters in order; the best one scores
    # 5 for a letter that starts a word, 3 for one right after the last,
    # 1 anywhere else (all together in one place: 20 + 3 a letter, +15 at a word start)
```

## The quick bar

Click the star beside any command in the palette to pin it. Pinned commands appear as a row of buttons under the menus. A pinned setting looks pressed while it's on.

- **Click** a button to run its command.
- **Right-click** a button to move it left or right, or take it off the bar.
- **+** at the end opens the palette, so you can pin more.

The bar is hidden while nothing is pinned. Your pins are saved with your preferences.

## Focus mode

Press <kbd>F11</kbd> (or **View → Focus mode**) for just the canvas, full screen: no menus, tabs, panels or status bar. A hint at the top says how to get out, then fades.

![Focus mode: the apple tree fills the screen with nothing around it, and a hint at the top says "Focus mode: F11 or Esc to leave · Ctrl+K for every command".](images/focus-mode.png)

Every shortcut still works, and <kbd>Ctrl</kbd>+<kbd>K</kbd> reaches everything else. Press <kbd>F11</kbd> again to leave, or <kbd>Esc</kbd> when there's no selection or stroke to cancel (with a selection, the first <kbd>Esc</kbd> deselects as usual).

<kbd>Tab</kbd> still hides only the panels, keeping the menus, tabs and status bar. In the browser, focus mode hides the same things but can't make the page full screen; use the browser's own full screen (usually <kbd>F11</kbd>) as well.

## Tips

- **Pin what you use most** from the menus: an export at your usual scale, **Outline…**, or a colour vision check.
- **Run a script by name:** your scripts appear in the palette as "Run script: …".
- **Reopen a file** by typing part of its name: recent files are in the palette too.
- **Change the keys** in **Preferences → Shortcuts**: the palette and focus mode are listed under View.
