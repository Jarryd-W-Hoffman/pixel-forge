# Normal maps and lighting

A **normal map** tells a game engine which way each pixel of a sprite faces, so its 2D lights can shade the sprite as if it were round: lit on the side facing a torch, dark on the far side. Pixel Forge can make one from your art, lets you paint and fix it by hand, previews the lighting on the canvas, and exports it beside your sprite sheets.

![The potion lit by a warm light to its upper left: the glass is bright on that side and falls into shadow on the right, and the cork and neck are shaded too. The Lighting panel shows the light's colour, height, reach and ambient level.](images/lighting.png)

## How a normal map works

Each pixel of a normal map is a direction, stored as a colour:

| Channel | Means | 0 | 128 | 255 |
| --- | --- | --- | --- | --- |
| Red | Across | Faces left | Neither | Faces right |
| Green | Up and down | Faces down | Neither | Faces up |
| Blue | Out of the screen | (edge on) | Half | Straight at you |

So a flat surface facing you is `#8080ff`, the light blue-violet normal maps are known for. Pixel Forge uses **green up**, as Godot, Unity (with URP 2D lights), Defold and most other engines do. For an engine that wants green down (DirectX style), invert the green channel of the exported `_n.png`.

## Normal layers

A normal map lives on a **normal layer**: an ordinary layer marked as holding a normal map. A normal layer:

- **isn't part of the art**: it's left out of the canvas (unless it's the layer you're on), PNG, GIF and sheet exports, and the composite a script sees;
- **is exported beside the art** as `name_n.png`, laid out exactly like the sheet (see [Exporting it](#exporting-it));
- **can be painted on** like any layer.

Right-click a layer and choose **Make a normal map layer** (or **Make an ordinary layer** to undo it). Normal layers are saved in `.pxf` files, and in Aseprite files as the layer's user data `pixel-forge:normal`, which Aseprite keeps.

## Generate one

**Image → Normal map…** makes a normal map from the art you see, in every frame, on a new normal layer above the current one. It also turns on the lighting preview.

![The Generate normal map dialog: bevel 3 px, detail 30%, strength 1, and a preview of the potion's normal map.](images/normal-dialog.png)

| Setting | Does |
| --- | --- |
| **Bevel** | How many pixels in from the edges the surface rounds off. 0 leaves the edges flat |
| **Detail** | How much lighter colours stand out from darker ones, so highlights and shading in the art become bumps |
| **Darker colours stand out** | The other way round, for art where dark lines are raised (like engraving) |
| **Strength** | How steep the slopes are |

```text
height(pixel):
    bevel part  = min(distance to the nearest clear pixel, bevel) / bevel
    detail part = brightness (0–1), or 1 − brightness if darker stands out
    height = bevel part × bevel / 2 + detail part × detail × 2

normal(pixel):
    across = height(right) − height(left)
    down   = height(below) − height(above)
    normal = normalise(−across × strength, down × strength, 1)   # x right, y up, z out
    colour = (normal × 0.5 + 0.5) × 255
```

A generated map is a starting point. Pixel art usually looks best with a hand-touched map: flat planes on a crate, sharp creases on armour.

## Paint normals by hand

When you're on a normal layer, the canvas shows the normal map over the art, and the side panel has a **ball**. Its pixels are the colours of a surface facing every way: click (or drag on) the ball where it faces the way you want, and that colour becomes your primary colour. **Flat** picks `#8080ff`.

![On the Normals layer: the canvas shows the potion's normal map, and the side panel's ball has the colour of an up-and-left facing surface picked.](images/normal-map.png)

Then paint with any tool. Some ways to work:

- Block in big planes with the pencil and fill: top faces up (green), the left side left (cyan-ish), the right side right (pink-ish).
- Generate a map, then fix the places the generator can't know about, like a sword's sharp edge or a flat belt buckle.
- Keep the lighting preview on while you paint: it updates as you draw.

## The lighting preview

**View → Lighting preview** (or the checkbox in the side panel's **Lighting** section) lights the art on the canvas with a point light. The light **follows the pointer**, so move it around the sprite to check the shading from every side. Untick **follows pointer** to fix it in the middle of the canvas.

| Setting | Does |
| --- | --- |
| **Light** | Its colour |
| **Height** | How far above the canvas it is, in pixels. Low lights rake across the surface and show every bump; high lights shade more evenly |
| **Reach** | How far it reaches: at this distance it's half as bright |
| **Ambient** | Light that reaches everywhere, so the far side isn't black |

Pixels with no normal map under them are lit as flat. The preview only changes what you see: drawing, saving and exporting use the unlit art.

```text
lit(pixel):
    n = normal map colour, decoded (flat where there's none)
    l = normalise(light − pixel, with the light `height` above)
    diffuse = max(0, n · l) × 1 / (1 + (distance / reach)²)
    colour = art × (ambient + diffuse × light colour × (1 − ambient) × 1.6)
```

## Exporting it

Wherever Pixel Forge writes a sprite sheet or PNG of art with normal layers, it writes the normal map beside it, with the same layout and the same name plus `_n`:

| Export | Writes |
| --- | --- |
| **Export animation** as a sprite sheet | `hero-sheet.png`, `hero-sheet_n.png` (and the JSON) |
| [Sync](17-git-and-game-engines.md#sync-to-game) sheet, Godot and Unity targets | `hero.png`, `hero_n.png` |
| Sync PNG target | `hero.png`, `hero_n.png` (the first frame) |

A trimmed or packed sheet places each frame's normals exactly where its art is.

In the engines:

- **Unity:** the [Unity target's importer](17-git-and-game-engines.md#unity) gives the sprites the normal map as their `_NormalMap` secondary texture, so URP 2D lights use it with no setup.
- **Godot 4:** make a **CanvasTexture** with the sheet as its **Diffuse** texture and `_n.png` as its **Normal Map**, and use it as the sprite's texture. Then add a **PointLight2D**.
- **Others:** load `_n.png` as a linear (not sRGB) texture with nearest filtering, and give it to your lit sprite shader.
