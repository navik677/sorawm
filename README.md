<div align="center">

<h1>空 sora</h1>

<p>A tiling Wayland compositor with animations, written in Rust on top of <a href="https://github.com/Smithay/smithay">smithay</a>.<br><em>sora</em> (空) means “sky” in Japanese.</p>

<p>
<a href="https://github.com/navik677/sorawm/actions/workflows/ci.yml"><img src="https://github.com/navik677/sorawm/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/navik677/sorawm/releases/latest"><img src="https://img.shields.io/badge/release-0.3.0%20alpha-fe8019.svg" alt="0.3.0 alpha"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-fabd2f.svg" alt="MIT"></a>
</p>

<p><b>English</b> · <a href="docs/README.uk.md">Українська</a> · <a href="docs/README.ja.md">日本語</a> · <a href="docs/README.es.md">Español</a></p>

<p><a href="#install">Install</a> · <a href="#configuration">Configuration</a> · <a href="#ipc">IPC</a> · <a href="CHANGELOG.md">Changelog</a></p>

<img src="docs/assets/demo.webp" alt="Recorded in sora 0.2.0 with the bundled Gruvbox config and Quickshell bar." width="100%">

<sub>Recorded in sora 0.2.0 with the bundled Gruvbox config and Quickshell bar. <a href="https://github.com/navik677/sorawm/releases/download/v0.2.0/sora-0.2-demo.mp4">Full-quality video (1080p, 60 fps)</a></sub>

</div>

> **⚠️ Alpha 0.3** — early software: expect bugs, rough edges and breaking
> changes. It runs as a native session (`sora --drm`) or nested in a window.
> The native backend has only been tested on one laptop so far.

## Screenshots

<table>
<tr><td width="50%"><img src="docs/assets/spiral.webp" alt="Spiral (dwindle)"><br><sub>Spiral (dwindle)</sub></td><td width="50%"><img src="docs/assets/master.webp" alt="Master"><br><sub>Master</sub></td></tr>
<tr><td width="50%"><img src="docs/assets/grid.webp" alt="Grid"><br><sub>Grid</sub></td><td width="50%"><img src="docs/assets/floating.webp" alt="Floating window"><br><sub>Floating window</sub></td></tr>
</table>

## Purpose

- **A smooth tiling experience on pure Wayland**: spiral dwindle, master and grid
  layout, workspaces, quick keybinds, smooth animations — designed for
  Wayland from the ground up, with no X11 habits bolted on.
- **Compositor-as-core**: sora implements the window management core only.
  Bars, launchers, lock screens and taskbars are *external* shell modules
  (e.g. [Quickshell](https://quickshell.outfoxxed.me/) configs) coupled
  through standard Wayland protocols and a simple line-based IPC socket.
- **Protocol correctness first**: a wlcs conformance gate runs the real
  compositor against the official Wayland test-suite, with an explicit,
  justified allowlist for the few tests sora deliberately fails.
- **A readable codebase**: small crates, a pure unit-tested layout engine,
  a `HANDOFF.md` that records every design decision and its rationale.

## Features

### Tiling & windows
- Three tiling layouts per workspace: spiral dwindle (default), master
  (large master + stacked column) and grid; switch via IPC or keybind
- Workspaces/tags with a smooth switch animation (carousel slide)
- Tiles can be dragged to a new place and resized with the mouse
- Floating windows: toggle, pointer drag, edge resize, z-order and focus
- Configurable appearance: inner/outer gaps, rounded corners, thin
  active/inactive borders, opacity and Dual Kawase background blur
- Focus and swap by order or by direction, keyboard resize, split toggle,
  pseudotiling and a special (overlay) workspace
- Window states: client-requested maximize / fullscreen / minimize
  (`xdg_toplevel` requests honored, mirrored to taskbars)
- Window rules: floating, workspace, opacity and size by `app_id` / title
- XDG popups with full pointer + keyboard seat grabs and repositioning

### Shells & integration
- Layer-shell (`zwlr_layer_shell_v1`) with exclusive zones — multiple
  bars/docks reserve space without overlapping; the workarea re-flows around
  them dynamically when a bar maps, restyles or exits, scaling/clamping
  tiled and floating windows to fit; keyboard interactivity
  (`Exclusive`/`OnDemand`) supported
- Foreign toplevels, both variants: `ext_foreign_toplevel_list_v1` and
  `zwlr_foreign_toplevel_manager_v1` (wlroots-style shells like Quickshell)
- Output management: `wl_output` v4 + `zxdg_output_manager_v1` v3,
  fractional scaling taken from the parent session (HiDPI)
- Session lock: `ext_session_lock_v1` server (lock screens render above
  everything; a crashed locker leaves the session locked and can be
  restarted with a hotkey)
- Idle inhibition + notifications: `zwp_idle_inhibit_manager_v1` and
  `ext_idle_notify_v1` (idle daemons/shells see real input activity)
- Clipboard & activation: `wl_data_device`, primary selection
  (`zwp_primary_selection_device_manager_v1`), `zwlr_data_control_v1` and
  `ext_data_control_v1` for clipboard managers, `xdg_activation_v1` tokens
- HiDPI & cursors: `wp_fractional_scale_v1`, `wp_viewporter`, `wp_cursor_shape_v1`
- Screen capture: `zwlr_screencopy_v1` (shm) — works with `grim`,
  recording tools and `xdg-desktop-portal-wlr`
- XWayland: `Xwayland` is spawned automatically, X11 windows join the same
  tiling/floating layout and taskbars, and `DISPLAY` is exported to
  autostart and keybind-spawned commands; clipboard/primary selection are
  bridged between Wayland and X11 clients
- IPC control socket + `sora-cli` frontend with a `subscribe` event stream

### Rendering
- Custom GLES render pipeline with damage tracking
- Animations at the output refresh rate for windows, layers, workspaces, borders
  and focus, each with its own style and spring or bezier curve
- Rounded corners, SDF active/inactive borders, floating shadows and
  Dual Kawase blur behind translucent windows/layer surfaces
- Configurable appearance via `[appearance]` (hot-reloaded)

### Engineering
- `calloop` event-driven loop (winit, Wayland display fd, IPC socket,
  `notify` config file watcher and timers); idle CPU near zero
- TOML config with hot-reload (`~/.config/sora/config.toml`), copyable
  commented `config.example.toml` in the repo root
- Autostart (`[autostart] exec-once`) for Quickshell, wallpaper, clipboard
  manager, notifications, etc.
- Unit tests for layout, config, IPC and state (focus, workspaces,
  layer-shell exclusive zones, window rules) using a headless protocol
  harness
- wlcs conformance gate under a headless cage parent (never touches your
  session)
- GitHub Actions CI: fmt + clippy (`-D warnings`) + build + tests

## Status — Alpha 0.3

Tiling, input, rendering, animations, shell integration and the native DRM
session work. What changed since 0.2 is in the [changelog](CHANGELOG.md).

The last full wlcs conformance run was made on alpha 0.1: **121 tests passed +
5 expected failures** (allowlisted with written justification). It has not been
repeated since.

Not implemented yet: multi-GPU and a built-in screen-sharing portal. Several
screens and plugging them in work nested and in tests, but have not been tried on
real displays yet.

`HANDOFF.md` records the full decision log, verified behaviour and known
limitations; `STATUS.md` tracks open work.

## Architecture

```
crates/
  sora/                 the compositor
    main.rs             calloop setup and event sources
    app.rs              shared state, tick, config reload, autostart
    drm.rs              native session: DRM/KMS, libinput, libseat
    input.rs            pointer/keyboard input, keybinds, spawn
    actions.rs          directional focus/swap, resize, special workspace
    render.rs           GLES scene, corners, borders, shadows, blur
    drag.rs             moving and resizing windows with the pointer
    state.rs            protocol handlers, window map, focus, layout glue
    layout.rs           pure layout engine: spiral/master/grid (no wayland deps)
    effects.rs          [animations] config, styles and curves (pure)
    anim.rs             runs the animations: springs, beziers, last pictures
    session_lock.rs     ext-session-lock ownership, locker restart
    xwayland.rs         Xwayland and X11 windows
    screencopy.rs       zwlr-screencopy (grim, wf-recorder)
    night.rs            the night light
    idle.rs             [idle]: lock, screen off, suspend
    zoom.rs             magnifies around the pointer
    screens.rs          several screens
    overview.rs         all workspaces at once
    gestures.rs         touchpad gestures
    idle_notify.rs      ext-idle-notify
    zwlr_toplevel.rs    zwlr-foreign-toplevel server
    ipc.rs              unix-socket control interface
    config.rs           TOML config (binds, monitors, input, rules, ...)
    test_support.rs     headless Wayland client harness for tests
  sora-cli/             thin IPC client (`sora-cli workspaces`, …)
  sora-lock/            the lock screen, a separate ext-session-lock client
  sora-config/          the config in its layers; `sora-config` writes overrides.toml
  sora-wallpaper/       wallpaper switcher, derives the colour theme
  sora-wlcs/            wlcs conformance gate harness
  test-client/          protocol probes: --lock, --toplevels, --inhibit
packaging/              installer, login session, portal preferences
shell/                  sora-shell: bar, launcher, hidden panels, notifications
presets/                clyde, gruvbox, ascii-cyber
examples/
  quickshell-sora-demo/ warm Gruvbox/amber bottom bar and OSD (Quickshell)
  quickshell-sora-wallpaper/ the wallpaper picker (`sora-wallpaper pick`)
  config.gruvbox.toml   matching configuration, installed by default
```

Data flow: keyboard/pointer events arrive from winit (nested) or libinput
(native), are dispatched through smithay's input machinery into `state.rs`, which owns
the window map and asks the pure `layout.rs` engine where windows go.
Clients see a standards-compliant Wayland compositor; shells see foreign
toplevels + the IPC socket. Nothing shell-specific is compiled in.

## Building

### Requirements

- Linux; runs both nested inside an existing Wayland/X11 session (winit
  backend) and natively on DRM/KMS + libinput via libseat/logind (`--drm`)
- For the native session: a seat/logind session on an active TTY or xdg
  seat manager, and a GPU with KMS support
- Recent stable Rust (edition 2024 → Rust **1.88+**; developed on 1.100)
- System libraries (Fedora):

```sh
sudo dnf install rust cargo gcc pkgconf-pkg-config \
  wayland-devel libxkbcommon-devel libinput-devel \
  libseat-devel mesa-libgbm-devel mesa-libEGL-devel mesa-libGL-devel \
  libdrm-devel systemd-devel pam-devel
```

Debian/Ubuntu (Rust from [rustup](https://rustup.rs) if the packaged one is older):

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libinput-dev libseat-dev libgbm-dev libdrm-dev libudev-dev libegl-dev libgl-dev \
  libpam0g-dev
```

Arch:

```sh
sudo pacman -S --needed base-devel rust wayland libxkbcommon libinput seatd \
  mesa libdrm systemd-libs pam
```

### Runtime dependencies

Required: a GPU driver with EGL and OpenGL ES (Mesa) and the shared versions of
the libraries above. A native session also needs logind or `seatd`. Everything
else is optional; `packaging/install.sh` lists most of what is missing.

| Program | Used for |
| --- | --- |
| `Xwayland` | X11 applications |
| `quickshell` | `sora-shell`, the demo bar, the wallpaper picker |
| `cliphist`, `wl-clipboard`, `wf-recorder` | clipboard history and recording in `sora-shell` |
| `swaylock` | another lock screen instead of `sora-lock` (or `hyprlock`, `gtklock`, `waylock`) |
| `kitty` / `foot` | terminal, `alt+enter` (or `alacritty`, `wezterm`, `xterm`) |
| `swaybg` | wallpaper (`sora-wallpaper`) |
| `ffmpeg` | videos as wallpaper |
| `grim` | screenshots, `print` |
| `wpctl` (WirePlumber) | volume keys and the bar |
| `brightnessctl` | brightness keys |
| `wl-clipboard`, `cliphist` | clipboard history |
| `playerctl` | media keys |
| `cava`, `songrec` | the sound as bars; which song is playing |
| `translate-shell`, `ddcutil`, `wvkbd` | translations, brightness of other displays, on-screen keyboard |
| `nmcli` (NetworkManager) | network name in the bar |
| `xdg-desktop-portal-wlr` | screen sharing |

### Build

```sh
cargo build            # debug → target/debug/sora
cargo build --release  # → target/release/sora
```

### Install

```sh
packaging/install.sh
```

One step: builds the release binaries and installs `sora`, `sora-cli`,
`sora-lock`, `sora-wallpaper`, `sora-shell` and `sora-session` into `/usr/local/bin` (it asks for `sudo`), adds
the PAM service `/etc/pam.d/sora-lock`, registers the
**sora** session for login managers (SDDM, GDM, greetd frontends) and creates
the default Gruvbox/amber configuration and bar in `~/.config` — existing
files there are never overwritten. It also lists optional programs that are
missing (bar, launcher, terminal).

Then log out and pick **sora**, or run `exec sora-session` on a TTY.
`packaging/install.sh --uninstall` removes the system files; `--help` lists
`--prefix`, `--destdir` (for packagers) and `--no-build`.

## Running

### Nested (development & trying it out)

```sh
sora                    # or ./target/debug/sora
```

A window appears inside your current session. Point clients at it:

```sh
WAYLAND_DISPLAY=sora-0 foot
WAYLAND_DISPLAY=sora-0 kitty
```

Logs default to `info`; override with `RUST_LOG`, e.g. `RUST_LOG=sora=debug`.

A desktop entry for nested trial runs ships in `packaging/sora.desktop`.

### Native session (DRM/KMS + libinput)

```sh
sora --drm            # or SORA_BACKEND=drm sora
```

This acquires the DRM device and input devices through `libseat`/logind and
drives the displays of one graphics card directly. It must run from the **active TTY login** (or via a display-manager
session), not from inside an existing graphical session. The installed
`sora-session` wrapper is what login managers start: it creates missing user
configuration, sets the session environment and logs to
`~/.local/state/sora/session.log` (previous session: `session.log.old`).

```sh
exec sora-session     # from a TTY; `exec` so that quitting sora logs out
```

greetd with tuigreet: `tuigreet --sessions /usr/share/wayland-sessions`, or
set `command = "sora-session"` directly. `ctrl+alt+F1`…`F12` switch virtual
terminals.

Multi-GPU is not implemented yet, several displays are untested, and the native
backend has only been tested on one laptop (2880×1800, 120 Hz): keep another
session installed.

### Lock screen

`ctrl+alt+l` or `sora-cli lock` starts `sora-lock`, the lock screen that comes
with sora: clock, date, password field, the active keyboard layout and a status
line (wrong password, Caps Lock). `Esc` clears the field. Settings in `[lock]`,
read each time the screen locks:

| Key | Meaning |
| --- | --- |
| `show_clock` | the clock |
| `show_date` | the date |
| `show_input` | the password field; typing works without it too |
| `show_layout` | the layout next to the field |
| `show_status` | the status line |
| `fingerprint` | a finger known to `fprintd` unlocks too; needs `/etc/pam.d/sora-lock-fingerprint` |
| `language` | `en`, `uk`, `es`, `ja`, `de`, `fr`, `pl`; default: the system language |
| `background` | a picture (PNG, JPEG, WebP) or a colour; default: the wallpaper |
| `text_color`, `input_color`, `accent_color`, `error_color` | `"#rrggbb"` or `"#rrggbbaa"` |
| `font` | font family |
| `command` | run another `ext-session-lock-v1` client; the keys above then do nothing. `""` turns locking off |

All `show_*` keys are `true` by default. Without `command` sora starts the first
installed of `sora-lock`, `swaylock`, `hyprlock`, `gtklock` and `waylock`. The
password is checked by the PAM service `sora-lock`, else `swaylock` or `login`;
with none of them `sora-lock` refuses to lock, because nobody could unlock.

The lock screen always starts in the **first** layout of `[input.keyboard]
layout`, so put the one your password is typed in first. Switching layouts works
there as usual; unlocking brings the previous layout back.

If the locker crashes, the session **stays locked** on a dark red screen, as
the protocol requires. Press `ctrl+alt+l` to start the locker again (this
shortcut always works there, even if it is not in your binds), or run
`sora-cli lock` from another TTY or SSH. Nothing but a locker can unlock the
session.

### Sleep and lock when idle

```toml
[idle]                    # seconds without input, 0 = never (the default)
lock = 600
screen_off = 660
screen_off_locked = 60    # instead of screen_off, once it is locked
suspend = 1800
suspend_on_ac = false     # also while plugged in
```

sora does this itself, no `swayidle` or `hypridle` is needed. A video that plays
holds it back, and so does `sora-cli awake on` (AWAKE in the right panel, a sign
in the bar while it lasts). Everything is also under SLEEP & NIGHT in the settings.

In a native session `sora-sleep-lock` locks the screen **before** the computer
goes to sleep, whoever asked for it: the lid, the power key or `systemctl
suspend`. `loginctl lock-session` works too. It needs `gdbus` (glib2).

### Night light

```toml
[night_light]
mode = "auto"             # on, off (the default), auto: between `from` and `to`
temperature = 4000        # kelvin, 1800 to 6500; less is warmer
from = "21:00"
to = "7:00"
```

Built in, without `wlsunset`; it fades, works nested too, and screenshots keep the
true colours. `sora-cli nightlight toggle`, NIGHT LIGHT in the right panel, or
the settings. With `auto`, what you switch by hand holds until the next change.

### Wallpaper and colour theme

```sh
sora-wallpaper pick        # carousel of thumbnails with search
sora-wallpaper set FILE
sora-wallpaper random
sora-wallpaper restore     # the last choice; used in [autostart]
```

A panel opens above the bar, framed like your windows (`[appearance]` borders); the
desktop previews the picture in the middle and its colours, except in terminals. Type to search, move with the arrows or
the wheel, apply with `Enter` or a click, press `Ctrl+R` for a random picture and `Esc` to close. The shipped
configuration binds `alt+w` (choose) and `alt+shift+w` (random). Pictures are
JPEG, PNG or WebP, and mp4, webm, mkv, mov or GIF: `swaybg` draws pictures,
`quickshell` plays videos (without sound) and shows the picker. Videos need `ffmpeg`
and Qt 6 Multimedia. The graphics card decodes them if its driver has the codec
(`vainfo` lists them; VP9 and AV1 usually work, H.264 often needs an extra package).
They stop while a fullscreen window hides them. To start with a video, set
`default = "~/Videos/loop.webm"` in `[wallpaper]`.

The colours of the desktop follow the picture: window borders, demo bar, on-screen
display and `sora-lock`, which also shows the wallpaper unless `[lock] background`
is set. The theme is always dark, with readable text on any picture.

```toml
[wallpaper]
directory = "~/Pictures/Wallpapers"
default = "~/Pictures/wallpaper.png"   # until something is chosen
theme = true                           # false: change only the picture
on_change = "dunstctl reload"          # optional; $WALLPAPER is the picture
```

Generated files, rewritten on every change:

| File | Use |
| --- | --- |
| `~/.config/sora/theme.toml` | colours that sora and `sora-lock` read on top of `config.toml`; delete it to get your own back |
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`; open windows change at once |
| `~/.config/sora/theme/fuzzel.ini` | `include=~/.config/sora/theme/fuzzel.ini` at the top of `fuzzel.ini`, without a `[colors]` section of its own |
| `~/.config/sora/theme/foot.ini`, `alacritty.toml`, `ghostty` | the other terminals; open windows change at once |
| `~/.config/sora/theme/gtk.css` | GTK 3 (best with `adw-gtk3`) and GTK 4 programs, from their next start |
| `~/.config/sora/theme/qt5ct.conf`, `qt6ct.conf` | colour schemes for qt5ct and qt6ct; needs `QT_QPA_PLATFORMTHEME=qt6ct` |
| `~/.config/sora/theme/dunstrc` | `dunstctl reload ~/.config/dunst/dunstrc ~/.config/sora/theme/dunstrc` in `on_change` |
| `~/.config/sora/theme/colors.json` | for bars and scripts |

`sora-wallpaper apps` lists the programs that can use them, `sora-wallpaper apps on foot` adds the line to
the configuration of one, `apps off foot` takes it out. The file as it was is kept beside it
as `.before-sora`. The buttons in Settings > COLOURS & FONT do the same.

### Light and dark

```toml
[appearance]
theme_mode = "auto"        # light, dark, auto
day_start = "08:00"
night_start = "20:00"

[wallpaper]
light = "~/Pictures/day.jpg"
dark = "~/Pictures/night.jpg"

[palette.dark]
accent = "#8ec07c"
```

All lines are optional. Without `theme_mode` colours are dark and follow the
wallpaper, and other programs are left alone. With it, sora changes the colours,
the wallpaper and the desktop setting `color-scheme` together (GTK, and through
xdg-desktop-portal Qt and browsers; GTK 3 themes called `NAME` and `NAME-dark`
are swapped). That setting is shared with your other desktop sessions.
A wallpaper you pick while `light` or `dark` is set counts for that half only.
`[palette.light]` and `[palette.dark]` fix single colours: `background`,
`surface`, `outline`, `muted`, `foreground`, `accent`, `accent_dim`, `alert` and
`color0` to `color15` for terminals.

Switch with `sora-shell toggle theme`, in the right sidebar, or with
`sora-config set appearance.theme_mode auto`.

### Touch screens

```toml
[input.touch]
enabled = true
transform = "normal"       # 90, 180, 270, flipped, flipped-90, ...
```

Leave `transform` out unless touches land in the wrong place because the panel is
turned against the picture (sora does not turn the picture itself). In `sora-shell`
a swipe from the left or right edge opens that sidebar, a swipe down from the middle
third of the top edge opens the top panel, and a tap outside closes what is open.

### Presets

```sh
sora-cli preset list
sora-cli preset apply gruvbox     # clyde, gruvbox, ascii-cyber
sora-cli preset save my-rice      # how it looks now, as a new preset
sora-cli preset reset             # as config.toml says
```

A preset is a folder in `~/.config/sora/presets/` with a `preset.toml`: `[appearance]`
(borders, radius, opacity, blur, gaps), `[shell]` `font`, `opacity`, `notifications`, `osd`, `launcher`, `[shell.bar]`, animations,
`[palette.dark]`, `[palette.light]`, and `[wallpaper]` `dark` and `light` with files in
the folder. Without a wallpaper yours stays. `presets/gruvbox` in the repository is an
example. A preset can only change the look: everything else in it, commands above all,
is ignored. It may bring `kitty.conf`, `btop.theme` and `fastfetch.jsonc` (or
`kitty-light.conf`, ...); without them sora makes files for these programs from the
colours:

| File | Use |
|---|---|
| `~/.config/sora/theme/kitty.conf` | `include ~/.config/sora/theme/kitty.conf`, follows at once |
| `~/.config/sora/theme/btop.theme` | `color_theme` in `btop.conf`, with the full path; read when btop starts |
| `~/.config/sora/theme/fastfetch.jsonc` | `fastfetch -c ~/.config/sora/theme/fastfetch.jsonc` |

### The settings window

`sora-shell toggle settings`, SETTINGS in the right sidebar, or "Sora Settings" in the
launcher: presets, light and dark, wallpaper, corners, gaps, opacity and blur; refresh
rate and scale of the display, touchpad, mouse and touch screen; panels, weather and AI;
and all key combinations, which can be moved to other keys. Everything works at once
and is kept in `overrides.toml`; ↺ goes back to what `config.toml` says.
How often the AI card looks is `[shell] ai_interval` (15) and `ai_limits_interval` (300),
in seconds.

The window also makes a look of your own: BAR has position, style, labels, size and the
order of everything on the bar; COLOURS & FONT single colours for light and dark and the
font; APPEARANCE tiling and animations. SAVE AS PRESET keeps all of it. In the file:

```toml
[shell.bar]
position = "bottom"      # top, bottom, left, right
style = "boxes"          # boxes, plain, solid, islands
labels = "text"          # text, icons (Nerd Font), values
workspaces = "numbers"   # numbers, dots, roman, kanji
workspaces_shown = 0     # so many are always there
size = 28
font_size = 13
margin = 0               # more than 0 lets it float
spacing = 4
opacity = 0.94           # solid and islands
clock = "HH:mm"
date = "ddd dd MMM"
left = "workspaces title"
middle = "date clock"
right = "tray recorder privacy awake night keyboard profile ai cpu memory battery brightness volume network messages power"
# also: launcher media weather theme settings tasks timer

[shell]
notifications = "top-right"   # top-left, bottom-left, bottom-right
osd = "bottom"                # or top
launcher = "bottom"           # top, center

[shell.dock]             # pinned and running programs; also the bar module `tasks`
show = "never"           # auto: at the lower edge; always
size = 40
pinned = "firefox foot"  # desktop ids; right click on an icon pins it
```

### Changing settings from programs: overrides.toml

`config.toml` is yours: no program writes it. `sora-config set KEY VALUE` and
the buttons in `sora-shell` write `~/.config/sora/overrides.toml`, which has the
same format and wins over `config.toml`. Tables are merged key by key, `[[monitor]]`
by `name`, and a `[[bind]]` replaces the one with the same keys (`action = "none"`
removes it). Delete a line or the file to go back; the last version is kept as
`overrides.toml.bak`.

### The shell: sora-shell

A complete desktop for sora, made with [Quickshell](https://quickshell.outfoxxed.me/):
bar, launcher, notifications, on-screen display, session menu and three hidden
panels. Frames follow `[appearance]`, colours follow the wallpaper.

**Rest the pointer at the edge of the screen** for half a second to open a panel; it closes when
the pointer leaves it. Top, in the middle third of the edge: clock, calendar, media,
weather. Left: system load, network traffic, busiest programs, AI. Right: Wi-Fi, Bluetooth, night light, power profile, do not disturb, stay
awake, game mode, airplane mode, recording, volume (of each program too), devices, microphone,
brightness, notifications.
Opened by a click on the bar or a key, a panel stays until Esc or a click elsewhere.

```toml
[autostart]
exec-once = ["sora-shell", "wl-paste --watch cliphist store"]

[shell]
edges = true      # open the panels at the screen edges
city = ""         # weather; asks open-meteo.com only when a city is set
battery_suspend = 3   # percent, on battery; 0: never
lyrics = false    # true: asks lrclib.net for the lyrics of the song that plays
calendars = ""    # ics files, folders, https addresses: "~/.calendars, https://..."
translate_to = "" # e.g. uk; empty: the language of the system
desktop_clock = "none"   # a clock on the wallpaper: center, top-left, ... bottom-right
# The chat: any server that speaks OpenAI's protocol. Empty: OpenRouter if
# openrouter_key_file is set, else the server of ai_url.
chat_url = ""     # e.g. http://127.0.0.1:11434/v1
chat_model = ""   # e.g. llama3.2; OpenRouter chooses without one
# chat_key_file = "~/.config/chat.key"
ai_url = ""       # address that answers while your model server runs, e.g. .../health
# openrouter_key_file = "~/.config/openrouter.key"   # shows the balance
```

An own module for the bar: its text is the last line that a command writes. Then
put its name into a group of `[shell.bar]`, or add it in Settings > BAR. Without
`interval` the command keeps running and each new line is shown at once.

```toml
[shell.module.updates]
command = "dnf -q check-update | grep -c ."
interval = 3600          # seconds
word = "UPD"             # and `icon`, for the bar with icons
click = "kitty -e sudo dnf upgrade"
```

With `lyrics = true` the top panel shows synchronised lyrics of the current song; a
click on a line jumps there. A `.lrc` file beside a local song is used without asking
anybody.

With `[animations.layer_open]` or `layer_close` in your config add this rule, or sora
moves the panels a second time:

```toml
[[layer_rule]]
namespace = "sora-shell-*"
animate = false
```

The AI card on the left shows whether the model server at `ai_url` runs (checked
every 15 seconds, with a notification when that changes; `ai_name` overrides the
model name), and today's tokens of Claude Code and opencode from their local logs,
without cache reads. The Claude reset time is an estimate: the providers do not
publish the limits of subscriptions. Needs `python3` and `curl`.

Notifications not dismissed yet are kept for a week in `~/.local/state/sora/notifications.json`, readable
only for you; `[shell] notification_history = false` keeps nothing.

`sora-shell` is also the notification daemon, so do not start dunst or mako with it.
For binds: `sora-shell toggle PANEL` with `launcher`, `clipboard`, `emoji`,
`calculator`, `web`, `commands`, `top`, `dashboard` (left), `sidebar` (right), `session`, `keys`, `translate`, `chat` or `desk`; also
`sora-shell bar`, `keyboard`, `player`, `quiet`, `clear`, `record`, `close` and `snip`.

`sora-shell snip` freezes the screen to choose a part of it: drag a region, click a window
(arrow keys go through them), or press Enter for everything. The row at the bottom, or Tab, says what
happens with it: `copy` (copies and saves in `~/Pictures/Screenshots`), `edit` (draw first: pen,
arrow, box, marker, text, cover; keys 1 to 6, Ctrl+Z), `text` (needs `tesseract`), `qr` (needs
`zbarimg`), `record`, `colour`. Each can be given directly, as in `sora-shell snip colour`; `snip window`
and `snip screen` ask nothing. `[shell] screenshots` is another folder, `record_sound` is `none`,
`system` or `microphone`.
The launcher finds programs, what they offer ("New private window"), open windows and sora's own
commands. `=` calculates, `;` searches the clipboard (Delete forgets an entry), `:` emoji, `>`
commands, `?` the web, with the address in `[shell] search` (`%s` is what was typed), and `@`
translates what follows it after Enter (needs `translate-shell`, or a model for the chat).

`calendars` are read when the top panel opens; a dot marks days with appointments, a click on a day
shows them. Nothing is written to a calendar. `alt+u` opens a to-do list, notes and a timer, kept in
`~/.local/state/sora/desk.json`. Displays with a cable have a brightness slider in the right panel
(needs `ddcutil` and access to `/dev/i2c-*`). `sora-shell keyboard` shows an on-screen keyboard (needs `wvkbd`).

### With a shell (Quickshell demo bar)

```sh
cp -r examples/quickshell-sora-demo ~/.config/quickshell/sora-demo
WAYLAND_DISPLAY=sora-0 quickshell -c sora-demo
```

The demo is a warm Gruvbox/amber bottom bar: tags on the left (active
highlighted, occupied marked), date/time in the center (`04 Nov   23:20`),
and CPU, MEM, BRI, VOL and WLAN on the right. It talks to sora through
`sora-cli` only (override the binary with `SORA_CLI=/path/to/sora-cli`).
A matching warm configuration lives in
[`examples/config.gruvbox.toml`](examples/config.gruvbox.toml).

### Adapting an existing Quickshell shell

Minimal Quickshell setups (bar, clock, system widgets, taskbar) can be
adapted to sora with small changes:

- **Works out of the box**:
  - Bars, panels, and wallpapers via `zwlr_layer_shell_v1` (with
    `exclusiveZone` and `wl_surface.frame` callbacks).
  - Taskbars / window lists via `ToplevelManager`
    (`zwlr_foreign_toplevel_manager_v1` v3: title, app id, activation,
    window states, activate/close requests).
  - Compositor-independent modules (clock, audio via PipeWire/WirePlumber,
    battery, NetworkManager, Bluetooth, MPRIS, D-Bus notifications, SNI
    tray icons).
- **Changes needed in the shell**:
  1. Replace any compositor-specific workspace provider with the IPC event
     stream (`sora-cli subscribe` emits `workspace active=N count=M`,
     `tags active=N occupied=... layout=... count=M`, `keyboard ...` and `activewindow`)
     and switch via `sora-cli workspace N` / `tag N` (**0-based**).
  2. Replace active-window widgets with `ToplevelManager` (event-driven,
     preferred) or `sora-cli activewindow`, and close/focus actions with
     `sora-cli` or `ToplevelHandle` requests.
  3. Disable built-in lock screen modules if targeting Quickshell 0.3.1
     (its lock client violates strict `ext-session-lock-v1` configure
     ordering and is disconnected by smithay).
  4. Window previews and screenshot widgets work through `zwlr_screencopy_v1`
     (implemented); blur, rounded corners and borders are rendered by sora
     itself, so shells do not need to emulate them.
  5. When running nested, start the shell with `WAYLAND_DISPLAY=sora-0`.
- **Current caveats to expect** (tracked in `STATUS.md`):
  - Popups/menus use full pointer + keyboard xdg-popup seat grabs
    (outside-click dismissal, Escape, nested grabs, `reposition_request`).
  - The bundled demo bar uses the IPC `subscribe` event stream (no polling).
  - `Background`/`Bottom` layers are hit-tested before normal windows.

Start from a lightweight bar/shell config rather than a heavily coupled
desktop suite.

## Configuration

File: `~/.config/sora/config.toml` — **reloaded automatically on change**.
Unknown keys are ignored, unknown binds are dropped with a warning (a typo
cannot brick your keymap). Without a config file, defaults apply.

A fully commented, ready-to-copy example lives in
[`config.example.toml`](config.example.toml) at the repo root. Minimal shape:

```toml
[general]
workspaces = 5      # number of workspaces/tags (default: 4)
gap = 6             # logical px between tiled windows (default: 0)
layout = "spiral"   # spiral (dwindle) | master | grid

[appearance]
border_width = 2
border_radius = 10
active_border_color = "#4c8cff"
inactive_border_color = "#40404d"
opacity = 1.0
blur_enabled = false
blur_radius = 12
blur_passes = 3
gaps_in = 6
gaps_out = 0

[animations]
speed = 1.0         # all animations at once
[animations.curves]
tide = { stiffness = 340, damping = 0.82 }
ebb = [0.3, 0.0, 0.2, 1.0]
[animations.window_open]
style = "popin"
curve = "tide"
[animations.layer_open]
style = "slide"
[animations.workspace]
style = "slidefade"
[animations.border]
curve = "ebb"
duration = 220      # milliseconds, beziers only

[decoration]
border_width = 2
border_active = "#4c8cff"
border_inactive = "#40404d"
background = "#1a1a1f"

[input.keyboard]
layout = "us,ua"
variant = ",winkeys"
options = "grp:alt_space_toggle"
repeat_rate = 25
repeat_delay = 600

[input.touchpad]
natural_scroll = true
tap_to_click = true
accel = 1.0
gestures = true          # three fingers sideways: workspaces, up: overview
swipe_fingers = 3        # or 4
pinch = "sora-shell toggle launcher"   # three fingers or more; "" for nothing

[input.mouse]
natural_scroll = false
accel = 1.0

[[monitor]]
name = "*"          # matches the nested NESTED-0 output
width = 1600
height = 900
refresh = 120
scale = 1.25
x = 0
y = 0

[[window_rule]]
app_id = "kitty"    # case-insensitive exact match
title = "scratch"   # case-insensitive substring
floating = true
pinned = true       # floating, and on every workspace
width = 900
height = 600
opacity = 0.95

[[window_rule]]
app_id = "mpv"
workspace = 3

[[layer_rule]]              # bars, launchers, notifications
namespace = "sora-shell-*"  # exact, or the beginning and `*`
animate = false             # for programs that move by themselves

# Lock screen for ctrl+alt+l / `sora-cli lock`.
[lock]
background = "~/Pictures/wallpaper.png"   # or a colour
language = "uk"            # en uk es ja de fr pl
show_date = false          # every element has a switch
# command = "swaylock"     # use another locker

[autostart]
exec-once = [
  "sora-shell",
  "sora-wallpaper restore",
  "wl-paste --watch cliphist store",
]

# Spawn a terminal with alt+enter (the default).
[[bind]]
keys = "alt"
key = "enter"
action = "spawn"
command = "kitty"

# Move the focused window to workspace 2 with alt+shift+2.
[[bind]]
keys = "alt shift"
key = "2"
action = "movetoworkspace"
arg = 1             # 0-based workspace index
```

### Animations

Each event has its own table under `[animations]`; writing the table turns the
event on, `enabled = false` turns it off (in `[animations]`: all of them).
Without the section windows zoom and glide and workspaces slide.

- Events: `window_open` `window_close` `window_move` `fullscreen` `floating`
  `workspace` (on by default), `minimize` `restore` `special` `layer_open`
  `layer_close` `border` `pulse` `dim`
- Window and layer styles: `fade` `zoom` `popin` `slide` `drop` `squash` `none`
- Workspace styles: `slide` `slidevert` `fade` `slidefade` `zoom` `stack` `none`
- Curves: `soft` `smooth` `gentle` `bouncy` `snappy` `linear` `ease` `ease-in`
  `ease-out` `ease-in-out` `expo-out` `overshoot`, or a name from `[animations.curves]`: `{ stiffness, damping }` or `[x1, y1, x2, y2]`
- Other keys: `side` (`auto` `top` `bottom` `left` `right`, for `slide`), `scale` (where `zoom`/`popin` start), `speed`, `duration`, `strength` (`pulse`, `dim`)

A new tile appears once the program has drawn at the size of the tile (at most half
a second), and the others make room at the same moment.
The ANIMATIONS page of the settings window has all these events and a button to try them.

`refresh` in `[[monitor]]` is optional: a native session takes the panel's
fastest mode at its preferred resolution, a nested one the parent monitor's
rate. A native mode is chosen by a rule that names the output (`eDP-1`), not by
`"*"`, and changes live.

**Several screens.** Each one shows a workspace of its own; going to a workspace
that another screen shows goes to that screen. The pointer crosses where the screens
touch: `x` and `y` in a rule that names the output say where it is, in logical
pixels, the others follow to the right. A window that is dragged comes along.
Unplugged, a screen leaves its windows on their workspace. There can be as many
screens as workspaces. `SORA_NESTED_SCREENS=2` splits a nested window into two
screens, to try it.

Hot-reload updates gaps, rounded corners/radius, opacity, blur, border
colors, workspace count, default layout, XKB layout and monitor
scale/refresh without a restart; `exec-once` commands run once at startup. Window rules are applied on the first commit (when the client has
sent its `app_id` and title).

> Note: **bind digits are human-facing (alt+1 = first workspace), but
> `arg` and IPC indices are 0-based** (`movetoworkspace arg = 1` moves to
> the *second* workspace).

### Bind reference

| Field | Meaning |
| --- | --- |
| `keys` | Modifiers, space-separated: any of `super`, `shift`, `ctrl`, `alt` (default: `alt`) |
| `key` | Key name: letters `a`–`z`, digits `0`–`9`, `enter`, `escape`, `tab`, `space`, `print`, arrows (`up`…), `volumeup`/`volumedown`/`mute`/`micmute`, `playpause`, `brightnessup`/`brightnessdown`. Also `comma`, `period`, `slash`, `semicolon`, `minus`, `equal`, `nexttrack`, `prevtrack`, `play`, `pause`, `wheelup`, `wheeldown`; `keys = ""` binds a key without modifiers |
| `action` | See the action table below |
| `arg` | Numeric argument (workspace index, 0-based) for `workspace` / `movetoworkspace` |
| `command` | Shell command for `action = "spawn"` (required) |
| `x`, `y` | Pixels for `action = "resize"` (negative shrinks) |
| `repeat` | `true`: keep firing while the key is held |
| `locked` | `true`: a `spawn` bind that also works on the lock screen |

### Actions

| Action | Extra fields | Effect |
| --- | --- | --- |
| `close` | — | Close the focused window |
| `togglefloating` | — | Float / tile the focused window |
| `togglepin` | — | Float it and keep it on every workspace |
| `focusoutput` / `movetooutput` | `output` (`next`, `prev` or a name) | Go to another screen / take the window there |
| `togglemaximized` | — | Maximize / restore |
| `togglefullscreen` | — | Fullscreen / restore |
| `toggleminimized` | — | Minimize / restore |
| `focusnext` / `focusprev` | — | Cycle keyboard focus |
| `overview` | — | All workspaces at once |
| `zoomin` / `zoomout` | — | Magnify the screen around the pointer |
| `switchernext` / `switcherprev` | — | Window switcher: live thumbnails of all windows while the modifier is held; release picks, `escape` cancels |
| `swapnext` / `swapprev` | — | Swap the focused window with its neighbour |
| `focusleft` / `focusright` / `focusup` / `focusdown` | — | Focus the nearest window in that direction |
| `swapleft` / `swapright` / `swapup` / `swapdown` | — | Swap tiles in that direction |
| `resize` | `x`, `y` | Resize: floating windows grow right/down, tiles (`spiral` layout) move the adjacent border |
| `togglesplit` | — | Flip the split around the focused tile (side by side / stacked) |
| `togglepseudo` | — | Pseudotile: the window only fills the middle of its tile |
| `togglespecial` / `movetospecial` | — | Show/hide the special workspace (an overlay) / send the focused window there |
| `workspacenext` / `workspaceprev` | — | Next/previous occupied workspace |
| `layoutnext` | — | Cycle the active workspace layout (`spiral` → `master` → `grid`) |
| `workspace` / `tag` | `arg` | Switch to workspace/tag `arg` |
| `movetoworkspace` / `movetotag` | `arg` | Move the focused window to workspace/tag `arg` |
| `spawn` | `command` | Run a command; the child gets sora's Wayland socket so it joins this compositor |
| `lock` | — | Start the locker, or restart it after a crash |
| `exit` | — | Quit sora |

### Default keybinds

The primary modifier is **Alt**, because nested-in-another-compositor
setups (the development loop) keep `super` for the parent. Remap for a
standalone session via `[[bind]]` entries.

| Keys | Action |
| --- | --- |
| `alt` + `enter` | open a terminal (first of kitty, foot, alacritty, wezterm, xterm) |
| `alt` + `q` | close focused window |
| `alt` + `v` | toggle floating |
| `alt` + `f` | toggle fullscreen |
| `alt` + `m` | minimize / restore |
| `alt shift` + `m` | toggle maximize |
| `alt` + `r` | cycle tiling layout (spiral → master → grid) |
| `alt` + `1`…`9` | switch to workspace |
| `alt shift` + `1`…`9` | move window to workspace |
| `alt` + `o` | overview of all workspaces: click, drag windows, arrows, `tab`, `enter`, `1`…`9`, `q` closes |
| `alt` + `tab` | window switcher |
| `alt` + `h` / `j` | focus previous |
| `alt` + `k` / `l` | focus next |
| `alt shift` + `h` / `j` | swap with previous neighbour |
| `alt shift` + `k` / `l` | swap with next neighbour |
| `ctrl alt` + `l` | lock the session / restart a crashed locker |
| `alt` + `d`, `c`, `period` | launcher, clipboard, emoji |
| `alt` + `a` / `t` / `s` | left, top, right panel |
| `alt` + `i`, `u` | chat, to-do list and timer |
| `alt` + `/` | all keys |
| `alt` + `p` | keep the window on every workspace |
| `alt` + `n` / `alt shift` + `n` | next screen / take the window there |
| `alt` + `=`, `-` | magnify the screen, and less |
| `alt` + `b` | hide or show the bar |
| `alt` + `comma`, `escape` | settings, session menu |
| `alt` + `w` / `alt shift` + `w` | choose a wallpaper, take a random one |
| `print`, `alt` + `print`, `shift` + `print` | screenshot of a part, the window, the screen |
| `alt shift` + `c` | pick a colour from the screen |
| media keys | volume, microphone, brightness, player; on the lock screen too |
| `alt shift` + `q` | exit sora |

Because a parent compositor usually keeps Super for itself, `nested_modifier`
lets one config serve both cases: with

```toml
[general]
nested_modifier = "alt"

[input.mouse]
drag_modifier = "super"   # move/resize windows with the mouse (default: alt)
focus_follows_mouse = true # hovering a window focuses it (default: true)
```

`super` in binds means Alt while sora runs nested and Super in a native session.

### Mouse

- **Touch screen**: a tap focuses a window or closes a menu; clients get all fingers.
- **Hover** a window: focus it, without raising it (`focus_follows_mouse`).
- **Click** on a window: focus and raise it.
- **alt + left-drag** on a tile: lift it out of the layout. It is tiled again
  where you drop it: left, right, above or below the tile under the pointer
  (before or after it in `master` and `grid`).
- **alt + right-drag** on a tile: move its nearest borders (`spiral` only).
- **alt + left-drag** on a floating window: move it. It stays floating.
- **alt + right-drag** on a floating window: resize it (near an edge the
  resize starts from that edge, otherwise from the bottom-right corner;
  minimum 50×50).
- While a drag/resize grab is active, pointer events are compositor-only —
  the client sees no motion or clicks during the grab.

### Window states

Clients may request maximized / fullscreen / minimized via `xdg_toplevel`;
sora applies them (a maximized floating window fills the area between the bars,
a tiled one keeps its tile; fullscreen covers the whole output including bars,
only overlay layers and launchers stay above it; minimized windows are hidden
and skip input) and
mirrors the flags to taskbars through `zwlr_foreign_toplevel_management_v1`.

## IPC

Socket: `$XDG_RUNTIME_DIR/sora.sock` (fallback `/tmp/sora.sock`). One text
line in, one line out. `sora-cli` forwards its arguments
verbatim:

| Command | Response | Meaning |
| --- | --- | --- |
| `sora-cli workspaces` | `active=N count=M` | Active + total workspace count |
| `sora-cli tags` | `tags active=N occupied=... layout=... count=M` | Active, occupied tags, current layout and total count |
| `sora-cli keyboard [next]` | `keyboard layout=ua index=N caps=on\|off name=...` | Keyboard layout and Caps Lock; `keyboard next` switches the layout |
| `sora-cli workspace N` / `tag N` | `ok` | Switch to workspace/tag `N` (0-based) |
| `sora-cli movetoworkspace N` / `movetotag N` | `ok` | Move focused window to workspace/tag `N` |
| `sora-cli layout [spiral\|master\|grid\|next]` | `layout <name>` | Query or switch the active workspace layout |
| `sora-cli focus next` / `prev` | `ok` | Cycle focus (aliases: `r`/`l`, `p`) |
| `sora-cli togglefloating` | `ok` | Toggle floating on focused window |
| `sora-cli togglepin` | `ok` | Keep the focused window on every workspace |
| `sora-cli close` | `ok` | Close focused window |
| `sora-cli activewindow` | `title WxH` | Focused window info (`none` if none) |
| `sora-cli lock` | `ok` / `error: ...` | Start or restart the locker (never unlocks) |
| `sora-cli output [NAME]` | `output name=eDP-1 size=… scale=… refresh=… rates=…` | A display, without a name the current one, and its refresh rates |
| `sora-cli zoom [in\|out\|off\|N]` | `zoom 2.00` | Magnify around the pointer |
| `sora-cli outputs` | `[{"name":"eDP-1","workspace":0,"focused":true,"x":0,…}]` | All screens as JSON, from left to right |
| `sora-cli focusoutput [next\|prev\|NAME]` / `movetooutput …` | `ok` / `error: …` | Go to another screen / take the focused window there |
| `sora-cli theme` | `theme mode=auto scheme=dark` | Theme mode and what it is now |
| `sora-cli reload` | `ok` / `error: …` | Read the configuration now and report mistakes |
| `sora-cli lockstatus` | `unlocked` / `locked` / `locked no-locker` | Lock state |
| `sora-cli overview [on\|off\|toggle]` | `ok` | All workspaces at once |
| `sora-cli windows` | JSON list | All windows, lowest first: id, title, app, workspace, place, state |
| `sora-cli focuswindow ID` | `ok` | Go to a window from `windows` |
| `sora-cli awake [on\|off\|toggle]` | `awake on\|off` | Hold back everything in `[idle]` |
| `sora-cli nightlight [on\|off\|auto\|toggle]` | `nightlight mode=… on=… temperature=…` | Warm colours |
| `sora-cli gamemode [on\|off\|toggle]` | `gamemode on\|off` | No effects, no sleep |
| `sora-cli screen [on\|off\|toggle]` | `screen on\|off` | The display; any input turns it on |
| `sora-cli exit` | `ok` | Quit sora |
| `sora-cli version` | `sora X.Y.Z` | Version |
| `subscribe` | event stream | Long-lived stream of state changes |

Any program can talk to the socket directly (it is a plain unix socket,
one request per connection). Sending `subscribe` switches the connection
to an event stream: it immediately receives the current `workspace
active=N count=M`, `tags active=N occupied=... layout=... count=M`,
`activewindow <info>` and `keyboard ...` lines, then a line whenever any value changes (no
polling needed).

## Development & testing

```sh
cargo fmt
cargo clippy --all-targets
cargo test                     # unit tests (layout, config, IPC, state)
node shell/tests/ics.test.mjs   # calendars of the shell
```

The wlcs conformance gate (needs a prebuilt [wlcs](https://github.com/canonical/wlcs)):

```sh
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

It spawns the real `sora` binary under a **headless cage parent**, runs the
official Wayland conformance suite against it, and compares failures to
`crates/sora-wlcs/conformance/expected-failures.txt` (each entry carries a
written justification; stale entries are flagged). Last full run
(alpha 0.1): **121 passed, 5 expected failures, exit 0**. It never touches your own
session.

CI (GitHub Actions) runs fmt, clippy with `-D warnings`, build and tests on
every push.

## Known limitations (Alpha 0.3)

- **One GPU**: displays on a second graphics card stay dark. Several displays on
  one card are supported but untested on real hardware.
- **No integrated screen-sharing portal**: screen capture works via
  `zwlr_screencopy_v1`, but PipeWire screen sharing still needs an external
  desktop portal daemon (e.g. `xdg-desktop-portal-wlr`). XWayland requires
  the `Xwayland` binary on `PATH`.
- **`xdg-decoration` is server-side only**: sora advertises
  `zxdg_decoration_manager_v1` and answers `Mode::ServerSide` (the thin SDF
  border is the only decoration). Clients that do not implement the protocol
  may still draw their own titlebars.
- **Scaling** defaults to the parent's factor when nested and to 1.0 in a native
  session; set `scale` in `[[monitor]]` to change it.
- Pointer-input conformance tests (synthetic injection) are not exercised —
  needs uinput or an in-process harness.

### Troubleshooting

- **A terminal opens maximized instead of tiled**: check the terminal's
  own state cache (kitty: `~/.cache/kitty/main.json` → `"window-state"`).
  A stale `"maximized"` entry is restored on every start.
- **Clients don't appear**: they must be pointed at sora's socket —
  `WAYLAND_DISPLAY=sora-0 <app>`.
- **Debugging**: `RUST_LOG=sora=debug sora` logs input, layout and IPC.

## Contributing

Bug reports and pull requests are welcome. Please keep the workflow:
`cargo fmt` + `cargo clippy` + `cargo test` clean before submitting, and
re-run the wlcs gate for protocol-visible changes. Commit messages in
English; never rebase published history.

## License

MIT — see [LICENSE](LICENSE).