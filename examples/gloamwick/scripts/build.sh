#!/usr/bin/env bash
# Build every asset: ./scripts/build.sh [name…]
# Each scripts/NAME.rhai starts with "// size W H" and imports kit.rhai;
# it's run on a blank canvas that size, giving art/NAME.pxf.
set -euo pipefail
cd "$(dirname "$0")/.."
PF=${PF:-pixel-forge}
mkdir -p art
names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for f in scripts/*.rhai; do n=$(basename "$f" .rhai); [ "$n" = kit ] || names+=("$n"); done
fi
for n in "${names[@]}"; do
  read -r _ _ w h < <(head -1 "scripts/$n.rhai")
  "$PF" --script "scripts/$n.rhai" --new "${w}x${h}" -o "art/$n.pxf"
  echo "art/$n.pxf (${w}×${h})"
done
