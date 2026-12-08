#!/usr/bin/env bash
# Install Pixel Forge for the current user on Linux: the binary, a desktop
# launcher, icons, and the .pxf file type.
#
#   ./scripts/install.sh               build a release binary and install it
#   ./scripts/install.sh --uninstall   remove everything this installed
#
# PREFIX defaults to ~/.local (binary in ~/.local/bin). Run from a release
# tarball, it installs the bundled binary instead of building one.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
prefix="${PREFIX:-$HOME/.local}"
bin_dir="$prefix/bin"
share="$prefix/share"
apps="$share/applications"
mime="$share/mime"
icons="$share/icons/hicolor"
sizes=(16 32 48 64 128 256 512)

# Refresh the desktop's caches, where the tools and folders exist.
refresh() {
    if command -v update-desktop-database >/dev/null && [[ -d "$apps" ]]; then
        update-desktop-database -q "$apps" 2>/dev/null || true
    fi
    if command -v update-mime-database >/dev/null && [[ -d "$mime/packages" ]]; then
        update-mime-database "$mime" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null && [[ -d "$icons" ]]; then
        gtk-update-icon-cache -q -t -f "$icons" 2>/dev/null || true
    fi
}

if [[ "${1:-}" == "--uninstall" ]]; then
    rm -f "$bin_dir/pixel-forge" "$apps/pixel-forge.desktop" "$mime/packages/pixel-forge.xml"
    for n in "${sizes[@]}"; do
        rm -f "$icons/${n}x${n}/apps/pixel-forge.png"
    done
    refresh
    echo "Pixel Forge uninstalled from $prefix"
    echo "(settings in ~/.config/pixel-forge and autosave in ~/.local/share/pixel-forge are kept)"
    exit 0
fi

if [[ -x "$root/pixel-forge" ]]; then
    binary="$root/pixel-forge" # release tarball
else
    if ! command -v cargo >/dev/null && [[ -f "$HOME/.cargo/env" ]]; then
        source "$HOME/.cargo/env"
    fi
    if ! command -v cargo >/dev/null; then
        echo "cargo not found: install Rust from https://rustup.rs, then run this again." >&2
        exit 1
    fi
    echo "Building a release binary (this takes a few minutes the first time)..."
    (cd "$root" && cargo build --release --quiet)
    binary="$root/target/release/pixel-forge"
fi

install -Dm755 "$binary" "$bin_dir/pixel-forge"
install -Dm644 "$root/packaging/pixel-forge.desktop" "$apps/pixel-forge.desktop"
install -Dm644 "$root/packaging/pixel-forge.xml" "$mime/packages/pixel-forge.xml"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
"$binary" --write-icons "$tmp"
for n in "${sizes[@]}"; do
    install -Dm644 "$tmp/pixel-forge-$n.png" "$icons/${n}x${n}/apps/pixel-forge.png"
done
refresh

echo "Pixel Forge installed to $bin_dir/pixel-forge"
case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "Note: $bin_dir isn't on your PATH; the launcher works, but add it to run pixel-forge from a terminal." ;;
esac
