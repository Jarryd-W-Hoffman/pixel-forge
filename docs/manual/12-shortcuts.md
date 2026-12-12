# Keyboard shortcuts

`Ctrl` means <kbd>⌘</kbd> on macOS. Tool keys work whenever you aren't typing in a text field.

These are the defaults. Almost every one can be changed in **File → Preferences… → Shortcuts** (<kbd>Ctrl</kbd>+<kbd>,</kbd>); see [Preferences](14-preferences.md#shortcuts). Menus and tooltips always show the keys in use.

## Tools

| Key | Tool | Key | Tool |
| --- | --- | --- | --- |
| <kbd>B</kbd> | Pencil | <kbd>O</kbd> | Ellipse |
| <kbd>E</kbd> | Eraser | <kbd>I</kbd> | Eyedropper |
| <kbd>G</kbd> | Fill | <kbd>M</kbd> | Select |
| <kbd>L</kbd> | Line | <kbd>H</kbd> | Pan |
| <kbd>U</kbd> | Rectangle | <kbd>D</kbd> | Gradient |
| <kbd>Q</kbd> | Lasso | <kbd>W</kbd> | Magic wand |
| <kbd>C</kbd> | Slice | <kbd>R</kbd> | Blur |
| <kbd>Shift</kbd>+<kbd>B</kbd> | Spray | <kbd>Shift</kbd>+<kbd>R</kbd> | Jumble |
| <kbd>Shift</kbd>+<kbd>L</kbd> | Curve | <kbd>Shift</kbd>+<kbd>U</kbd> | Polygon |
| <kbd>Shift</kbd>+<kbd>Q</kbd> | Contour | <kbd>T</kbd> | Text |
| <kbd>J</kbd> | Pose | | |

Tools that share a button in the tool strip: right-click the button for the others.

## Drawing

| Shortcut | Does |
| --- | --- |
| Left button | Paint with the primary colour |
| Right button | Paint with the secondary colour |
| <kbd>Alt</kbd>+click | Pick a colour (with any drawing tool) |
| <kbd>Shift</kbd> while dragging | Snap lines to 45°, square up rectangles and circles |
| <kbd>[</kbd> / <kbd>]</kbd> | Smaller / bigger brush |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | New brush from the selection |
| <kbd>Enter</kbd> | Finish a polygon or curve |
| <kbd>X</kbd> | Swap primary and secondary colours |
| <kbd>Shift</kbd>+click a swatch | Pick a shading ramp |
| Double-click a swatch | Edit the palette colour |
| <kbd>Esc</kbd> while dragging | Cancel the stroke or shape (or a waiting polygon or curve) |

## Selection and clipboard

| Shortcut | Does |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>A</kbd> | Select all |
| <kbd>Shift</kbd> while selecting | Add to the selection |
| <kbd>Alt</kbd> while selecting | Subtract from the selection |
| <kbd>Ctrl</kbd>+<kbd>D</kbd> or <kbd>Esc</kbd> | Deselect (committing a floating selection) |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> / <kbd>C</kbd> / <kbd>V</kbd> | Cut / copy / paste |
| <kbd>Delete</kbd> or <kbd>Backspace</kbd> | Clear the selection |
| Arrow keys | Nudge the selection 1 pixel |
| <kbd>Shift</kbd>+arrow keys | Nudge it 8 pixels |
| <kbd>Enter</kbd> | Commit a floating selection |

## History and files

| Shortcut | Does |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | New canvas |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | Open a project or PNG |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Save |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> | Save as |
| <kbd>Ctrl</kbd>+<kbd>W</kbd> | Close the tab |
| <kbd>Ctrl</kbd>+<kbd>Tab</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd> | Next / previous tab |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Preferences |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd> | Repeat the last [script](16-scripting.md) |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>J</kbd> | Open the [script editor](16-scripting.md#the-script-editor) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> or <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Redo |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Export PNG at the last scale |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> | Export animation (GIF or sprite sheet) |

## Animation

| Shortcut | Does |
| --- | --- |
| <kbd>P</kbd> | Play or pause |
| <kbd>,</kbd> / <kbd>.</kbd> | Previous / next frame (wraps around) |
| <kbd>Alt</kbd>+<kbd>,</kbd> / <kbd>Alt</kbd>+<kbd>.</kbd> | Move the selected cels a frame left / right |
| <kbd>Shift</kbd>-click a cel | Select a block of cels |

## Tilemaps

| Shortcut | Does |
| --- | --- |
| <kbd>Shift</kbd>+<kbd>H</kbd> | Flip the tile to place left-right |
| <kbd>Shift</kbd>+<kbd>V</kbd> | Flip it top-bottom |
| <kbd>Shift</kbd>+<kbd>T</kbd> | Turn it a quarter clockwise |

## View

| Shortcut | Does |
| --- | --- |
| Mouse wheel | Zoom in / out around the pointer |
| Middle-drag, or <kbd>Space</kbd>+drag | Pan |
| <kbd>0</kbd> | Fit the canvas to the window |
| <kbd>#</kbd> | Show / hide the pixel grid |
| <kbd>Tab</kbd> | Hide / show the panels |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | [Command palette](25-commands-and-focus.md): find and run any command |
| <kbd>F11</kbd> | [Focus mode](25-commands-and-focus.md#focus-mode): only the canvas, full screen |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>H</kbd> | Undo history window |

## Fixed

A few keys can't be changed: the arrow keys (nudging a selection), <kbd>Ctrl</kbd>+<kbd>X</kbd> / <kbd>C</kbd> / <kbd>V</kbd> (they come from the system clipboard), <kbd>Space</kbd>+drag, <kbd>Alt</kbd>+click to pick a colour, and <kbd>Shift</kbd> / <kbd>Alt</kbd> while drawing or selecting.
