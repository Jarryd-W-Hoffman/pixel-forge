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

### Other engines

Use a **Sprite sheet + JSON** target. The JSON is in Aseprite's format, so any Aseprite sheet importer reads its frames, durations and tags. The sheet also works as a plain texture, sliced by cell size: the cell size is the canvas size times the scale.

### From the command line

```sh
pixel-forge --sync art/*.pxf
```

This exports every project to its targets and prints each file written. A file with no targets, or a target that fails, is reported, and the command exits with status 1, so a build script or CI can sync all the art in one step.
