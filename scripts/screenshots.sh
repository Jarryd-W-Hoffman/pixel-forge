#!/usr/bin/env bash
# Render every documentation scene (see src/devshot.rs) into docs/manual/images.
set -euo pipefail
cd "$(dirname "$0")/.."
out=docs/manual/images
mkdir -p "$out"
cargo build --quiet
scenes=$(sed -n '/pub const SCENES/,/^];/p' src/devshot.rs | grep -o '"[a-z-]*"' | tr -d '"')
# Render into a virtual X display when Xvfb is installed: it works with the
# screen locked (a locked Wayland session stops redrawing windows) and gives
# every image the same size and 100% scaling.
run=()
if command -v xvfb-run >/dev/null; then
    run=(xvfb-run -a -s "-screen 0 1600x1000x24" env -u WAYLAND_DISPLAY)
else
    echo "(xvfb-run not found: rendering on the desktop, which must stay unlocked)"
fi
for scene in $scenes; do
    echo "  $scene"
    PF_SCENE="$scene" PF_SCREENSHOT="$out/$scene.png" "${run[@]}" ./target/debug/pixel-forge
done
# The running-game picture needs Godot 4: PF_GODOT=/path/to/godot
if [ -n "${PF_GODOT:-}" ]; then
    echo "  live-game (Godot)"
    PF_SHOT="$out/live-game.png" "${run[@]}" cargo test --quiet godot_screenshot -- --ignored
fi
