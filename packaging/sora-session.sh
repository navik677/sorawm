#!/usr/bin/env bash
# Start sora as a native Wayland session, from a login manager (greetd, SDDM,
# GDM) or from the active TTY. Not from inside another graphical session: it
# takes DRM/KMS + libinput through libseat.
#
# Usage: sora-session [--setup-user] [sora arguments...]
#   --setup-user  only create the default user configuration, then exit
#
# Binary lookup order: $SORA_BIN, next to this script, `sora` in PATH,
# ~/.cargo/bin/sora, target/release/sora of this repo checkout.
set -o pipefail

self_dir=$(CDPATH= cd -- "$(dirname -- "$(readlink -f -- "$0")")" && pwd)
# Installed layout: PREFIX/bin + PREFIX/share/sora. Checkout: packaging/.
if [ -d "$self_dir/../share/sora" ]; then
    share=$(CDPATH= cd -- "$self_dir/../share/sora" && pwd)
    default_config=$share/config.toml
    default_bar=$share/quickshell/sora-demo
else
    repo_root=$(CDPATH= cd -- "$self_dir/.." && pwd)
    default_config=$repo_root/examples/config.gruvbox.toml
    default_bar=$repo_root/examples/quickshell-sora-demo
fi

# First login: give the user a working configuration. Existing files are
# never touched.
setup_user() {
    local config_home=${XDG_CONFIG_HOME:-$HOME/.config}
    if [ ! -e "$config_home/sora/config.toml" ] && [ -r "$default_config" ]; then
        install -Dm644 "$default_config" "$config_home/sora/config.toml" &&
            echo "sora-session: created $config_home/sora/config.toml"
    fi
    if [ ! -e "$config_home/quickshell/sora-demo" ] && [ -r "$default_bar/shell.qml" ]; then
        install -Dm644 "$default_bar/shell.qml" "$config_home/quickshell/sora-demo/shell.qml" &&
            echo "sora-session: created $config_home/quickshell/sora-demo/shell.qml"
    fi
    return 0
}

if [ "${1:-}" = "--setup-user" ]; then
    setup_user
    exit
fi

if [ -n "${SORA_BIN:-}" ]; then
    bin=$SORA_BIN
elif [ -x "$self_dir/sora" ]; then
    bin=$self_dir/sora
elif command -v sora >/dev/null 2>&1; then
    bin=$(command -v sora)
elif [ -x "$HOME/.cargo/bin/sora" ]; then
    bin=$HOME/.cargo/bin/sora
elif [ -n "${repo_root:-}" ] && [ -x "$repo_root/target/release/sora" ]; then
    bin=$repo_root/target/release/sora
else
    echo "sora-session: sora binary not found; run packaging/install.sh or set SORA_BIN." >&2
    exit 1
fi

log_dir="${XDG_STATE_HOME:-$HOME/.local/state}/sora"
mkdir -p "$log_dir" 2>/dev/null || log_dir="${XDG_RUNTIME_DIR:-/tmp}"
log_file="$log_dir/session.log"
# Keep the previous session's log: it is the one that matters after a crash.
[ -f "$log_file" ] && mv -f "$log_file" "$log_file.old"

export XDG_CURRENT_DESKTOP=sora
export XDG_SESSION_DESKTOP=sora
export XDG_SESSION_TYPE=wayland
export SORA_SESSION=1
export RUST_LOG="${RUST_LOG:-sora=info}"
export RUST_BACKTRACE="${RUST_BACKTRACE:-1}"
# Keybinds and the bar call sora-cli by name.
export PATH="$(dirname -- "$bin"):$PATH"

{
    echo "sora-session: binary: $bin"
    echo "sora-session: log:    $log_file"
    setup_user
} 2>&1 | tee "$log_file"

# True unless the graphical session known to the user's systemd instance is
# provably over. Compositors hold a lock on their socket's lock file for as long
# as they live.
session_owner_alive() {
    local env display
    env=$(systemctl --user show-environment 2>/dev/null) || return 0
    display=$(sed -n 's/^WAYLAND_DISPLAY=//p' <<<"$env")
    if [ -z "$display" ]; then
        # DISPLAY alone: possibly an X11 session, which has no such lock.
        grep -q '^DISPLAY=' <<<"$env"
        return
    fi
    [[ $display = /* ]] || display=${XDG_RUNTIME_DIR:-}/$display
    [ -e "$display.lock" ] || return 1
    command -v flock >/dev/null 2>&1 || return 0
    ! flock -n "$display.lock" true
}

# End the graphical session a dead compositor left in the user's systemd
# instance. Its services either lost their display and count as failed, or live
# on (a failure monitor would report the old session's failures in the new one).
end_stale_session() {
    local unit
    command -v systemctl >/dev/null 2>&1 || return 0
    session_owner_alive && return 0
    timeout 10 systemctl --user stop graphical-session.target background-graphical.slice 2>/dev/null
    # Only units of the graphical session; other failures stay visible.
    systemctl --user list-units --state=failed --plain --no-legend --no-pager 2>/dev/null |
        while read -r unit _; do
            case " $(systemctl --user show -p PartOf --value -- "$unit") " in
            *" graphical-session.target "*) systemctl --user reset-failed -- "$unit" ;;
            esac
        done
    systemctl --user unset-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE 2>/dev/null
    return 0
}

# The previous compositor may have been killed before it could clean up.
end_stale_session

run=("$bin" --drm "$@")
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ] && [ ! -S "${XDG_RUNTIME_DIR:-}/bus" ] &&
    command -v dbus-run-session >/dev/null 2>&1; then
    run=(dbus-run-session -- "${run[@]}")
fi

"${run[@]}" > >(tee -a "$log_file") 2>&1
status=$?

# Undo what the default [autostart] handed to the user's systemd instance.
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user stop sora-session.target 2>/dev/null
fi
end_stale_session
echo "sora-session: sora exited with status $status (full log: $log_file)" | tee -a "$log_file"
exit "$status"
