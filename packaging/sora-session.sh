#!/bin/sh
# Start sora as a native Wayland session from a TTY login.
# Run this from the console TTY that is currently active (not from inside
# another Wayland/X11 session): it takes DRM/KMS + libinput through libseat.
export XDG_CURRENT_DESKTOP=sora
export XDG_SESSION_TYPE=wayland
exec "${SORA_BIN:-sora}" --drm "$@"
