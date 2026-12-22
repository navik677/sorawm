#!/bin/sh
# Start sora as a native Wayland session from a TTY login.
# Run this from the console TTY that is currently active (not from inside
# another Wayland/X11 session): it takes DRM/KMS + libinput through libseat.
#
# Binary lookup order: $SORA_BIN, `sora` in PATH, ~/.cargo/bin/sora,
# target/release/sora, target/debug/sora (relative to this repo checkout).
self_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(CDPATH= cd -- "$self_dir/.." && pwd)

if [ -n "${SORA_BIN:-}" ]; then
    bin=$SORA_BIN
elif command -v sora >/dev/null 2>&1; then
    bin=$(command -v sora)
elif [ -x "$HOME/.cargo/bin/sora" ]; then
    bin="$HOME/.cargo/bin/sora"
elif [ -x "$repo_root/target/release/sora" ]; then
    bin="$repo_root/target/release/sora"
elif [ -x "$repo_root/target/debug/sora" ]; then
    bin="$repo_root/target/debug/sora"
else
    echo "sora-session: sora binary not found." >&2
    echo "Build it with:  cd $repo_root && cargo build --release" >&2
    echo "or point SORA_BIN at your sora executable." >&2
    exit 1
fi

export XDG_CURRENT_DESKTOP=sora
export XDG_SESSION_TYPE=wayland
exec "$bin" --drm "$@"
