#!/usr/bin/env bash
# Export every art/*.pxf into export/, ready for a game engine.
set -euo pipefail
cd "$(dirname "$0")/.."
PF=${PF:-pixel-forge}
# keep the .import files beside the exports: Godot reads its import settings from them
find export -type f ! -name "*.import" -delete 2>/dev/null
mkdir -p export/{sprites,previews,tiles,ui,screens,game}
for n in hero slime bat coin campfire slash arrow; do
  # one sheet per sprite, with Aseprite-format JSON (frames, durations, tags)
  "$PF" --export --as sheet --json -o "export/sprites/$n.png" "art/$n.pxf"
  # animated previews, 4× and one per tag
  "$PF" --export --as gif --scale 4 --split-tags -o export/previews "art/$n.pxf"
done
"$PF" --export -o export/tiles/tiles.png art/tiles.pxf
"$PF" --export --split-slices -o export/tiles art/tiles.pxf
"$PF" --export -o export/ui/items.png art/items.pxf
"$PF" --export --split-slices -o export/ui art/items.pxf
"$PF" --export -o export/ui/ui_kit.png art/ui_kit.pxf
"$PF" --export --split-slices -o export/ui art/ui_kit.pxf
# the title screen, animated
"$PF" --export --as gif --scale 2 -o export/screens/title.gif art/title.pxf
for n in title pause options gameover hud; do
  "$PF" --export -o "export/screens/$n.png" "art/$n.pxf"
  "$PF" --export --scale 3 -o "export/screens/${n}@3x.png" "art/$n.pxf"
done
# the Godot game's own pieces: parallax layers, logo, banners, font
for n in sky hills_far hills_near logo font; do
  "$PF" --export -o "export/game/$n.png" "art/$n.pxf"
done
"$PF" --export --split-slices -o export/game art/banners.pxf
python3 - <<'PY'
# a BMFont file for font.png: characters 32-126, 6x10 cells, 16 a row
chars = [f"char id={c} x={(c - 32) % 16 * 6} y={(c - 32) // 16 * 10} width=6 height=10 xoffset=0 yoffset=0 xadvance=6 page=0 chnl=15"
         for c in range(32, 127)]
open("export/game/font.fnt", "w").write("\n".join([
    'info face="Plain 5x7" size=10 bold=0 italic=0 charset="" unicode=1 stretchH=100 smooth=0 aa=1 padding=0,0,0,0 spacing=0,0',
    "common lineHeight=10 base=7 scaleW=96 scaleH=60 pages=1 packed=0",
    'page id=0 file="font.png"',
    f"chars count={len(chars)}",
    *chars, ""]))
PY
# the palette, from the prelude
python3 - <<'PY'
import re
s = open("scripts/kit.rhai").read()
body = s[s.index("fn kit_palette()"):s.index("// Paint a picture")]
cols = dict(re.findall(r'(\w+): colour\("#([0-9a-f]{6})"\)', s))
open("export/palette.hex", "w").write("".join(cols[n] + "\n" for n in re.findall(r'"(\w+)"', body)))
PY
# the README's big previews
mkdir -p docs
"$PF" --export --as sheet --scale 4 -o docs/hero-sheet.png art/hero.pxf
"$PF" --export --scale 4 -o docs/tiles@4x.png art/tiles.pxf
"$PF" --export --scale 4 -o docs/items@4x.png art/items.pxf
"$PF" --export --scale 3 -o docs/ui_kit@3x.png art/ui_kit.pxf
find export -type f | wc -l
