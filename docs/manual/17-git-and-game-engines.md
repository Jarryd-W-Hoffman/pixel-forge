# Git and game engines

Pixel art lives in two places at once: in your project's history, beside the code, and in the game that shows it. Pixel Forge works with both:

- **Text projects** make `.pxf` files readable in version control, so a diff or a pull request shows the pixels that changed.
- **Sync to game** exports your art into the game's folders every time you save, including a ready-made Godot `SpriteFrames` with an animation for each tag.

## Text projects

A `.pxf` is normally **packed**: gzipped, with each image as base64 bytes. It's small, but to git it's an opaque binary blob, and every change looks like a rewrite of the whole file.

A **text** `.pxf` holds exactly the same project as plain, indented JSON. Each image is a list of rows, with one character for each pixel and a **key** that says which colour each character stands for:

```json
"key": {
  "0": "#000000ff",
  "b": "#e0543aff",
  "j": "#5cbf4aff"
},
"images": [
  [
    "............",
    "..jjjjjjjj..",
    "..jjjjjjjj..",
    "..jj0jj0jj..",
    "..jjjjjjjj..",
    "..jjbbbbjj..",
    "..jjjjjjjj..",
    "............"
  ]
]
```

Now `git diff` shows what changed, row by row. Here's the diff after moving one of the eyes:

```diff
@@ -32,8 +32,8 @@
       "............",
       "..jjjjjjjj..",
       "..jjjjjjjj..",
-      "..jj0jj0jj..",
-      "..jjjjjjjj..",
+      "..jjjjj0jj..",
+      "..jj0jjjjj..",
       "..jjbbbbjj..",
       "..jjjjjjjj..",
       "............"
```

Two people can edit different frames or layers of one sprite, and git merges them like code. A conflict is in rows of pixels you can see, not in a binary blob.

### Use them

- **For one file:** tick **File → Save as text**. It saves the file again straight away. Untick it to go back to packed.
- **For new projects:** set **Preferences → New projects** to **Text**.
- **Saving keeps the layout.** A text file stays text, and a packed one stays packed, whatever the preference says, so a shared repository doesn't flip between the two.
- **For a whole folder**, from a terminal:

  ```sh
  pixel-forge --layout text art/*.pxf     # or --layout packed
  ```

Text files are bigger: about one byte per pixel, plus the JSON around it, against a few bytes for a whole run of identical pixels when packed. A 64×64 sprite with 8 frames is around 40 KB as text. Git compresses its history anyway, so the repository grows about as much either way.

### How the codes are chosen

```text
codes for a document:
    "." is fully clear (0, 0, 0, 0)
    palette colour i gets code number i          # stable while the palette is
    other colours used get the numbers after, sorted by value
    width = the fewest characters that give every colour a code
    code number n, in base 91: digits 0-9, a-z, A-Z, then ! # $ % & ' ( ) * + , - / : ; < = > ? @ [ ] ^ _ ` { | } ~
```

Codes follow the palette, so drawing doesn't renumber them, and a diff shows only the rows you changed. Only colours you use go in the key. With up to 91 colours, a code is one character. A document with more (a photo-like image, say) gets two-character codes, and so on.

Text files are format version 3. Builds of Pixel Forge from before text projects can't open them: they say the file was made by a newer version. Packed files are still version 2, so older versions open them as before.

### Tips

- **Tell git which is which** in `.gitattributes`. Text projects diff as text automatically. To stop git trying to diff packed ones:

  ```gitattributes
  *.pxf -diff
  ```

  If your repository has both, put the packed ones in their own folder and use a pattern like `packed/*.pxf -diff`.
- **Hand-editing works:** change a character, or a colour in the key, and open the file. If a row is the wrong length or uses a code that isn't in the key, the error gives the row and column.

## Sync to game

**File → Sync to game…** lists **targets**: files exported again every time you save. Point one into your game's folder and the game sees your latest art without an export step.

![The Sync to game dialog with a Godot SpriteFrames target in ../game/sprites and a 4× sprite sheet in ../build, with Live on.](images/sync.png)

Choose **Add** and pick where the file goes. Each target has:

| | |
| --- | --- |
| **Kind** | What to write: see below |
| **Path** | Where, relative to the project file, so it works in anyone's checkout |
| **Scale** | 1× to 16×, with hard pixel edges |

| Kind | Writes |
| --- | --- |
| **Godot SpriteFrames** | A sprite sheet `name.png` and `name.tres`, a Godot 4 `SpriteFrames` with one animation per tag |
| **Unity sprites + animations** | A sprite sheet `name.png` and its JSON in a Unity project's `Assets`, plus Pixel Forge's importer, which slices it and makes an animation clip per tag |
| **Sprite sheet + JSON** | Every frame on one sheet, with [Aseprite-format JSON](11-exporting.md#json-data-for-game-engines) beside it, for Unity, Phaser, GameMaker and others |
| **PNG (first frame)** | A still image |
| **Animated GIF** | The whole animation |

The targets are saved in the `.pxf`, so everyone who opens the project syncs to the same places.

**Live** also exports a moment after each change, without saving. Switch to your game editor and the sprite is already up to date. Godot reloads changed files when its window comes back into focus.

That updates the files. To see the art change in the game *while it runs*, use the [live link](#live-preview-in-a-running-game).

### Godot

A Godot target writes into a Godot 4 project. Pixel Forge looks in the folders above the `.tres` for `project.godot` to work out the `res://` path of the sheet, so the target must be inside the project. The dialog warns if it isn't.

```text
sync to Godot (target hero.tres):
    root = nearest folder above with project.godot
    write hero.png: every frame, in a squarish grid
    write hero.tres:
        a texture: res://<path from root>/hero.png
        each frame used: an AtlasTexture, its region on the sheet
        for each tag (or one "default" animation with every frame):
            frames in the tag's direction (reverse, ping-pong)
            speed 10 fps; each frame's duration = its delay / 100 ms
            loop on
```

In Godot:

1. Add an **AnimatedSprite2D** and drag `hero.tres` onto its **Sprite Frames**.
2. Pick an animation (one per tag) and press play, or call `$AnimatedSprite2D.play("walk")` from a script.
3. For crisp pixels, set **Project Settings → Rendering → Textures → Default Texture Filter** to **Nearest**. Otherwise set **Texture → Filter** to **Nearest** on the node.

Frame timing matches Pixel Forge: a 250 ms frame lasts 2.5 times as long as a 100 ms one. To speed the whole animation up or down, change the node's **Speed Scale**, not the resource. The next sync overwrites the resource.

Art with [normal maps](21-normal-maps-and-lighting.md) also gets `name_n.png` beside every sheet and PNG target, laid out the same.

### Unity

A **Unity sprites + animations** target writes into a Unity project: pick a `.png` somewhere in its `Assets` folder. Pixel Forge looks above it for the folder holding `Assets` and `ProjectSettings`, and the dialog warns if there isn't one.

Each sync writes the sheet and its JSON, and makes sure **`Assets/Editor/PixelForge/PixelForgeImporter.cs`** is there and up to date. That's a small editor script (its source is in [`integrations/unity`](../../integrations/unity)). When Unity imports the sheet, it:

1. sets the texture up for pixel art: **Sprite** (Multiple), **Point** filter, no compression, no mipmaps, and on the first import 16 pixels per unit (times the scale). Change pixels per unit in the Inspector and it stays;
2. slices it into one sprite per frame, `hero_0`, `hero_1` …;
3. gives the sprites `hero_n.png`, if there is one, as their **`_NormalMap`** secondary texture, for URP 2D lights;
4. makes an **animation clip** per tag, `hero_walk.anim` and so on, that changes a SpriteRenderer's sprite, with each frame's own duration, in the tag's direction, looping;
5. makes **`hero.controller`**, an animator controller with a state per clip, if there isn't one yet.

```text
on import of hero.png, with a Pixel Forge hero.json beside it:
    texture: Sprite, Multiple, Point, uncompressed
    sprites: one per JSON frame, its rectangle flipped (Unity counts from the bottom)
    for each tag (or "default", every frame):
        keys: each frame of the tag's sequence at the sum of the durations before it,
              then the last frame again at the end, so it lasts its time
        update hero_<tag>.anim in place (references to it keep working)
    if there's no hero.controller: make one, a state per clip
```

In Unity:

1. Add a **Sprite Renderer** and an **Animator** to a GameObject.
2. Drag `hero.controller` onto the Animator's **Controller**. The first tag's clip plays; switch states from your scripts or with transitions in the Animator window.
3. Edit the art in Pixel Forge and save: Unity reimports when its window comes back into focus, and the clips update.

Clips are updated, not replaced, and the controller is only made once, so transitions and parameters you add to it are kept. The importer works in Unity 2021.3 and later.

### Live preview in a running game

Run your game, keep drawing, and the sprite changes in the game a moment later. You don't save, re-export or restart, and the animation that's playing keeps playing.

![A Godot game running: the red ball bounces, then turns blue mid-bounce when it's recoloured in Pixel Forge. The caption changes from "art as last synced" to "still running", and the game never stops.](images/live-game.gif)

**Set it up once:**

1. In **File → Sync to game…**, add a **Godot SpriteFrames** target in your game, as [above](#godot).
2. Press **Install the add-on in the Godot project**. That copies [`integrations/godot/addons/pixel_forge_live`](../../integrations/godot) into the project and turns it on (it adds an autoload, `PixelForgeLive`). If the Godot editor is open, also turn on **Pixel Forge Live** in **Project → Project Settings → Plugins**, so the editor keeps it.
3. Tick **Live link**. Pixel Forge listens for games on this computer, on port 47110.

![The Sync to game dialog's Live preview section: Live link ticked, listening on port 47110 with no games connected yet, and the button that installs the add-on in the Godot project.](images/live-link.png)

**Then:** run the game from Godot (<kbd>F5</kbd>) and draw. The status bar shows **Live: 1 game** while it's connected. Every sprite you change is sent to the game: switch tabs and that sprite is sent too. A game started later gets the latest art of every sprite sent so far. Close the game and start it again whenever you like: it reconnects by itself.

The add-on finds the sprites to update by what they show:

| Node | Updated when it shows |
| --- | --- |
| `AnimatedSprite2D`, `AnimatedSprite3D` | the `.tres` a Godot target writes |
| `Sprite2D`, `Sprite3D`, `TextureRect` | a synced PNG (the first frame) or sprite sheet (the whole sheet, so `hframes`/`vframes` keep working) |
| any of these | anything, if it has the metadata **`pixel_forge`** set to the sprite's name (its `.pxf` file name without `.pxf`), for sprites that aren't synced or aren't saved yet |

Nodes added later, like a spawned enemy or the next level, get the new art as they appear. For anything else, the autoload has a signal and a function:

```gdscript
func _ready() -> void:
	PixelForgeLive.updated.connect(func(sprite_name, frames, sheet):
		if sprite_name == "hero":
			$Portrait.texture = sheet)

# or, any time: the latest animations of a sprite (null until it arrives)
var frames := PixelForgeLive.frames_for("hero")
```

The live link only changes the running game. The files in your project change when you save (or with **Live** export on), so the art is still there next time.

**Safe to leave in:** the add-on does nothing in a release export (`OS.is_debug_build()` is false there), and Pixel Forge only listens on `127.0.0.1`, so other machines can't connect. To use another port, set `PIXEL_FORGE_LIVE_PORT` for the game.

```mermaid
sequenceDiagram
    participant PF as Pixel Forge
    participant G as Running game (PixelForgeLive)
    G->>PF: connect to 127.0.0.1:47110 (retries every second)
    PF-->>G: latest sheet of every sprite sent so far
    Note over PF: you draw
    PF-->>G: sprite: sheet PNG + frames, animations, res:// targets
    Note over G: build SpriteFrames and textures,<br/>swap them on the matching nodes,<br/>keep the playing animation and frame
```

```text
Pixel Forge, every frame while Live link is on:
    if no game is connected: wait
    if the sprite changed (or a game just joined) and 0.15 s have passed since the last send:
        send it: the frames on one sheet (1x) and what the game needs to place them

the game, on each message:
    sheet = the PNG; for each target scale, the sheet scaled up with hard edges
    frames = an AtlasTexture per frame, on the sheet
    animations = one per tag (in its direction) or "default", each frame its own duration
    for every node in the scene:
        if it shows one of the sprite's res:// targets, or is tagged pixel_forge = name:
            remember its animation, frame and whether it's playing
            give it the new art; play on from the same frame
```

**For other engines:** the link is a plain TCP stream, so a game in any engine can listen in. Each message is:

```text
"PFL1"   u32 JSON length   JSON   u32 PNG length   PNG       (u32: 4 bytes, big-endian)
```

```json
{
  "name": "hero",
  "width": 32, "height": 32,
  "frames": [{"x": 0, "y": 0, "duration": 0.1}, {"x": 32, "y": 0, "duration": 0.25}],
  "animations": [{"name": "walk", "frames": [0, 1, 2, 1]}],
  "targets": [{"kind": "godot", "res": "res://sprites/hero.tres", "sheet": "res://sprites/hero.png", "scale": 2}]
}
```

`frames` are at 1× on the PNG, each `width`×`height`; `duration` is in seconds. An animation lists frame numbers in play order. Unity has no live add-on yet: its sprites update when Unity reimports the synced files.

### Other engines

Use a **Sprite sheet + JSON** target. The JSON is in Aseprite's format, so any Aseprite sheet importer reads its frames, durations and tags. The sheet also works as a plain texture, sliced by cell size: the cell size is the canvas size times the scale.

### From the command line

```sh
pixel-forge --sync art/*.pxf
```

This exports every project to its targets and prints each file written. A file with no targets, or a target that fails, is reported, and the command exits with status 1, so a build script or CI can sync all the art in one step.
