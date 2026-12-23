#!/usr/bin/env bash
# One-step install: build sora, install it system-wide, register the login
# session and create the default configuration for the current user.
#
#   packaging/install.sh                 build + install (asks for sudo)
#   packaging/install.sh --uninstall     remove the system files again
#
# Options:
#   --prefix DIR    install prefix (default /usr/local)
#   --destdir DIR   staging root for packagers; skips the user configuration
#   --no-build      use the existing target/release binaries
#
# Run it as your normal user. User configuration is never overwritten.
set -euo pipefail

repo=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
prefix=/usr/local
destdir=
build=1
uninstall=0
while [ $# -gt 0 ]; do
    case $1 in
        --prefix) prefix=${2:?--prefix needs a directory}; shift ;;
        --destdir) destdir=${2:?--destdir needs a directory}; shift ;;
        --no-build) build=0 ;;
        --uninstall) uninstall=1 ;;
        -h | --help) sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "$0"; exit 0 ;;
        *) echo "install.sh: unknown option $1 (see --help)" >&2; exit 2 ;;
    esac
    shift
done
case $prefix in /*) ;; *) echo "install.sh: --prefix must be absolute" >&2; exit 2 ;; esac

if [ "$(id -u)" = 0 ] && [ -z "$destdir" ]; then
    echo "install.sh: run as your normal user, not root (sudo is used where needed)." >&2
    exit 1
fi

as_root=()
if [ -z "$destdir" ]; then
    command -v sudo >/dev/null || { echo "install.sh: sudo not found; use --destdir and copy manually." >&2; exit 1; }
    as_root=(sudo)
fi

bin=$destdir$prefix/bin
share=$destdir$prefix/share
# Login managers and portals only search the distribution directories.
sessions=$destdir/usr/share/wayland-sessions
portals=$destdir/usr/share/xdg-desktop-portal
units=$destdir$prefix/lib/systemd/user

if [ "$uninstall" = 1 ]; then
    "${as_root[@]}" rm -f "$bin/sora" "$bin/sora-cli" "$bin/sora-lock" "$bin/sora-wallpaper" "$bin/sora-config" "$bin/sora-shell" "$bin/sora-session" "$bin/sora-sleep-lock" \
        "$destdir/etc/pam.d/sora-lock" "$destdir/etc/pam.d/sora-lock-fingerprint" \
        "$destdir/etc/xdg/xdg-desktop-portal-wlr/sora" \
        "$share/applications/sora.desktop" "$share/applications/sora-settings.desktop" "$sessions/sora.desktop" \
        "$portals/sora-portals.conf" "$units/sora-session.target" \
        "$share/sora/config.toml" "$share/sora/quickshell/sora-demo/shell.qml" \
        "$share/sora/quickshell/sora-demo/Osd.qml" "$share/sora/quickshell/sora-demo/Theme.qml" \
        "$share/sora/quickshell/sora-wallpaper/shell.qml" "$share/sora/quickshell/sora-wallpaper/Theme.qml" \
        "$share/sora/quickshell/sora-wallpaper-video/shell.qml" \
        "$share/sora/quickshell/sora-shell/"*.qml "$share/sora/quickshell/sora-shell/"*.js "$share/sora/quickshell/sora-shell/emoji.txt" \
        "$share/sora/quickshell/sora-shell/ai-usage"
    for file in "$repo"/presets/*/*; do
        "${as_root[@]}" rm -f "$share/sora/presets/${file#"$repo"/presets/}"
    done
    echo "sora removed. Your configuration in ~/.config/sora was kept."
    exit 0
fi

if [ "$build" = 1 ]; then
    command -v cargo >/dev/null || { echo "install.sh: cargo not found; install Rust from https://rustup.rs" >&2; exit 1; }
    (cd "$repo" && cargo build --release --locked -p sora -p sora-cli -p sora-lock -p sora-wallpaper -p sora-config)
fi
target=${CARGO_TARGET_DIR:-$repo/target}/release
for name in sora sora-cli sora-lock sora-wallpaper sora-config; do
    [ -x "$target/$name" ] || { echo "install.sh: $target/$name is missing; run without --no-build." >&2; exit 1; }
done

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
for name in sora sora-session sora-settings; do
    sed "s|@BINDIR@|$prefix/bin|g" "$repo/packaging/$name.desktop" >"$stage/$name.desktop"
done

put() { "${as_root[@]}" install -Dm"$1" "$2" "$3"; }
put 755 "$target/sora" "$bin/sora"
put 755 "$target/sora-cli" "$bin/sora-cli"
put 755 "$target/sora-lock" "$bin/sora-lock"
put 755 "$target/sora-wallpaper" "$bin/sora-wallpaper"
put 755 "$target/sora-config" "$bin/sora-config"
# PAM only reads the system directories. A changed file is the admin's.
[ -e "$destdir/etc/pam.d/sora-lock" ] || put 644 "$repo/packaging/sora-lock.pam" "$destdir/etc/pam.d/sora-lock"
if [ -e "/usr/lib64/security/pam_fprintd.so" ] || [ -e /usr/lib/security/pam_fprintd.so ] || ls /usr/lib/*/security/pam_fprintd.so >/dev/null 2>&1; then
    [ -e "$destdir/etc/pam.d/sora-lock-fingerprint" ] || put 644 "$repo/packaging/sora-lock-fingerprint.pam" "$destdir/etc/pam.d/sora-lock-fingerprint"
fi
sed "s|@BINDIR@|$prefix/bin|g" "$repo/packaging/sora-xdpw.conf" >"$stage/sora-xdpw.conf"
[ -e "$destdir/etc/xdg/xdg-desktop-portal-wlr/sora" ] || put 644 "$stage/sora-xdpw.conf" "$destdir/etc/xdg/xdg-desktop-portal-wlr/sora"
put 755 "$repo/packaging/sora-session.sh" "$bin/sora-session"
put 755 "$repo/packaging/sora-sleep-lock.sh" "$bin/sora-sleep-lock"
put 644 "$stage/sora.desktop" "$share/applications/sora.desktop"
put 644 "$stage/sora-settings.desktop" "$share/applications/sora-settings.desktop"
put 644 "$stage/sora-session.desktop" "$sessions/sora.desktop"
put 644 "$repo/packaging/sora-portals.conf" "$portals/sora-portals.conf"
put 644 "$repo/packaging/systemd-user/sora-session.target" "$units/sora-session.target"
put 644 "$repo/examples/config.gruvbox.toml" "$share/sora/config.toml"
put 644 "$repo/examples/quickshell-sora-demo/shell.qml" "$share/sora/quickshell/sora-demo/shell.qml"
put 644 "$repo/examples/quickshell-sora-demo/Osd.qml" "$share/sora/quickshell/sora-demo/Osd.qml"
put 644 "$repo/examples/quickshell-sora-demo/Theme.qml" "$share/sora/quickshell/sora-demo/Theme.qml"
for name in shell Theme; do
    put 644 "$repo/examples/quickshell-sora-wallpaper/$name.qml" "$share/sora/quickshell/sora-wallpaper/$name.qml"
done
put 644 "$repo/examples/quickshell-sora-wallpaper-video/shell.qml" "$share/sora/quickshell/sora-wallpaper-video/shell.qml"
put 755 "$repo/shell/sora-shell" "$bin/sora-shell"
for file in "$repo"/shell/*.qml "$repo"/shell/*.js "$repo/shell/emoji.txt" "$repo/shell/ai-usage"; do
    put 644 "$file" "$share/sora/quickshell/sora-shell/${file##*/}"
done
for file in "$repo"/presets/*/*; do
    put 644 "$file" "$share/sora/presets/${file#"$repo"/presets/}"
done

[ -n "$destdir" ] && exit 0

"$bin/sora-session" --setup-user

have() { local name; for name; do command -v "$name" >/dev/null && return 0; done; return 1; }
missing() { echo "  - $1"; }
echo
echo "sora is installed. Log out and pick \"sora\" in your login manager,"
echo "or run sora-session from a TTY."
echo "Optional programs that are not installed:"
have quickshell || missing "quickshell: sora-shell (the whole desktop) and the wallpaper picker"
have kitty foot alacritty wezterm xterm || missing "a terminal (kitty or foot): alt+enter"
have Xwayland || missing "Xwayland: X11 applications"
have swaybg || missing "swaybg: wallpaper (sora-wallpaper needs it)"
have ffmpeg || missing "ffmpeg, and Qt 6 Multimedia for Quickshell: videos as wallpaper"
have grim || missing "grim: screenshots"
have playerctl || missing "playerctl: media keys"
have tesseract || missing "tesseract and its languages: text recognition in screenshots"
have zbarimg || missing "zbar: QR codes in screenshots"
have cliphist || missing "cliphist, wl-clipboard: clipboard history in sora-shell"
have wf-recorder || missing "wf-recorder: screen recording in sora-shell"
have cava || missing "cava: the sound as bars in the top panel"
have ddcutil || missing "ddcutil: brightness of displays with a cable"
have wvkbd-mobintl wvkbd-deskintl || missing "wvkbd: on-screen keyboard"
have trans || missing "translate-shell: translations in the launcher (a chat model can do it, too)"
have songrec || missing "songrec: which song is playing"
have gdbus || missing "gdbus (glib2): locking before sleep"
have wpctl || missing "wpctl (wireplumber): volume keys"
have brightnessctl || missing "brightnessctl: brightness keys"
echo "  (end of list)"
