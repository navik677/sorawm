#!/usr/bin/env bash
# Start sora as a native Wayland session from a TTY login.
# Run this from the console TTY that is currently active (not from inside
# another Wayland/X11 session): it takes DRM/KMS + libinput through libseat.
#
# Binary lookup order: $SORA_BIN, `sora` in PATH, ~/.cargo/bin/sora,
# target/release/sora, target/debug/sora (relative to this repo checkout).
set -o pipefail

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

log_dir="${XDG_STATE_HOME:-$HOME/.local/state}/sora"
mkdir -p "$log_dir" 2>/dev/null || log_dir="${XDG_RUNTIME_DIR:-/tmp}"
log_file="$log_dir/session.log"

export XDG_CURRENT_DESKTOP=sora
export XDG_SESSION_TYPE=wayland
export RUST_LOG="${RUST_LOG:-sora=debug}"
export RUST_BACKTRACE="${RUST_BACKTRACE:-1}"

echo "sora-session: binary: $bin" | tee "$log_file"
echo "sora-session: log:    $log_file" | tee -a "$log_file"
echo "sora-session: args:   --drm $*" | tee -a "$log_file"
newer=$(find "$repo_root/crates/sora/src" -type f -newer "$bin" -print -quit 2>/dev/null)
if [ -n "$newer" ]; then
    echo "sora-session: WARNING: $bin is older than $newer — rebuild with: (cd $repo_root && cargo build --release)" | tee -a "$log_file"
fi

"$bin" --drm "$@" > >(tee -a "$log_file") 2>&1
status=$?
echo "sora-session: sora exited with status $status (full log: $log_file)" | tee -a "$log_file"
exit "$status"
