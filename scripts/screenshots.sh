#!/usr/bin/env bash
# Render every documentation scene (see src/devshot.rs) into docs/manual/images.
set -euo pipefail
cd "$(dirname "$0")/.."
out=docs/manual/images
mkdir -p "$out"
cargo build --quiet
scenes=$(sed -n '/pub const SCENES/,/^];/p' src/devshot.rs | grep -o '"[a-z-]*"' | tr -d '"')
for scene in $scenes; do
    echo "  $scene"
    PF_SCENE="$scene" PF_SCREENSHOT="$out/$scene.png" ./target/debug/pixel-forge
done
