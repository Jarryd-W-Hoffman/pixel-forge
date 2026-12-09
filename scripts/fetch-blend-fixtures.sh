#!/usr/bin/env bash
# Download Aseprite's renders of every blend mode (from the MIT-licensed
# asefile crate's test data) for the blend-mode test:
#
#   ./scripts/fetch-blend-fixtures.sh
#   cargo test blend_modes_match_aseprite -- --ignored
#
# They're about 15 MB, so they aren't kept in the repository.
set -euo pipefail
dir="$(dirname "$0")/../tests/fixtures/aseprite/blend"
mkdir -p "$dir"
base="https://raw.githubusercontent.com/alpine-alpaca/asefile/main/tests/data"
for mode in normal multiply screen overlay darken lighten colordodge colorburn \
    hardlight softlight difference exclusion hue saturation color luminosity \
    addition subtract divide; do
  for ext in aseprite png; do
    f="blend_$mode.$ext"
    [[ -s "$dir/$f" ]] || curl -fsSL "$base/$f" -o "$dir/$f"
  done
done
echo "Blend fixtures in $dir"
