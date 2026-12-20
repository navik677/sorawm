# sora

A tiling Wayland compositor inspired by Hyprland, written in Rust on top of
[smithay](https://github.com/Smithay/smithay).

Goals:

- Dwindle-style tiling (master window + directional splits), like Hyprland
- Animations and transparency via a custom GLES render pipeline
- First-class Quickshell integration (layer-shell, foreign-toplevel-management,
  output-management, session-lock) plus a hyprctl-like IPC socket

## Status

M0–M5 of the roadmap are done (foundation, tiling, input/focus, rendering and
animations, shell integration); M6 (polish / daily driver) is landing.
`HANDOFF.md` records decisions, verified behaviour and known limitations;
`PLAN.md` the milestone breakdown.

Implemented so far:

- Dwindle tiling with per-workspace layouts (spiral: each new window
  splits the focused one, direction follows its aspect ratio), floating
  toggle with pointer drag/resize, focus cycling, window swaps, gaps
- Layer-shell (wlr-viewport style exclusive zones reserve space for bars)
- Foreign toplevels, both variants: `ext_foreign_toplevel_list_v1` (smithay)
  and `zwlr_foreign_toplevel_manager_v1` (for wlroots-style shells such as
  Quickshell), with title/app_id/activated/state tracking
- Window states: client-requested maximize/fullscreen/minimize (xdg_toplevel
  requests honoured, zwlr state mirroring, taskbar set/unset forwarded)
- Session lock: `ext_session_lock_v1` server; lock screens render above
  everything, keybinds go inert, dead lock clients auto-unlock
- Idle inhibition: `zwp_idle_inhibit_manager_v1`
- Output management: `wl_output` v4 + `zxdg_output_manager_v1` v3
- Fractional scaling taken from the backend (HiDPI) and kept on resize
- Animations: spring-based map fade-in and workspace-switch slide;
  damage-tracked GLES rendering
- Config hot-reload from `~/.config/sora/config.toml`
- IPC control socket in `$XDG_RUNTIME_DIR/sora.sock`, `sora-cli` frontend
- wlcs conformance gate (`crates/sora-wlcs/`): 126 tests, runs under a
  headless cage parent so it never touches the user's session

Deferred by design: blur, Xwayland, portal/screen-sharing (backlog), true
multi-monitor (the winit backend is single-window; needs a DRM/headless
backend to exercise).

## Architecture

```
crates/
  sora/          the compositor
    main.rs        event loop, render path, keybinds
    state.rs       protocol handlers, window map, focus, layout glue
    layout.rs      pure dwindle engine (no wayland deps, unit-tested)
    zwlr_toplevel.rs  zwlr-foreign-toplevel server
    ipc.rs         unix-socket control interface
    config.rs      TOML config (keybinds, workspace count)
    anim.rs        spring animation helper
  sora-cli/      thin IPC client (`sora-cli workspaces`, …)
  test-client/   protocol probes: --lock, --toplevels, --inhibit
```

The compositor is the core only: bars, locks and other shell pieces are
external modules (e.g. Quickshell configs) coupled through Wayland protocols
and the IPC socket, never compiled into sora. A demo shell lives at
`~/.config/quickshell/sora-demo/` (bar with workspaces + taskbar + clock).

## Building

System dependencies (Fedora):

```
sudo dnf install rust cargo libwayland libxkbcommon libinput libseat gbm mesa-libEGL mesa-libGL libdrm systemd-udev
```

(Other distros: the equivalent `libwayland`, `libxkbcommon`, `libinput`,
`libseat`, `libgbm`, `egl`/`gl`, `libdrm`, `libudev` packages.)

```
cargo build
```

## Installing

```
cargo install --path crates/sora
cargo install --path crates/sora-cli
```

(installs `sora` and `sora-cli` into `~/.cargo/bin`; needs the same system
dependencies as building). A nested-session desktop entry ships in
`packaging/sora.desktop` for trying sora from an existing session.

## Running (nested, for development)

```
./target/debug/sora
```

A window appears inside your current session. Point Wayland clients at it:

```
WAYLAND_DISPLAY=sora-0 <app>
```

Logs default to `info`; override with `RUST_LOG`, e.g. `RUST_LOG=sora=debug`.

## Configuration

`~/.config/sora/config.toml`, reloaded on change:

```toml
[general]
workspaces = 4
gap = 6          # logical px between tiled windows (0 = none)

[[bind]]
keys = "alt shift"
key = "q"
action = "close"
```

Actions: `close`, `togglefloating`, `togglemaximized`, `togglefullscreen`,
`toggleminimized`, `swapnext`, `swapprev`, `exit`, `focusnext`, `focusprev`,
`workspace` / `movetoworkspace` (with `arg` = workspace number).

Default keybinds (primary modifier is `alt`, since nested-in-another-
compositor setups — the development loop — keep `super` for the parent;
remap via `[[bind]]` for a standalone session):

| Keys | Action |
| --- | --- |
| `alt` + `q` | close focused window |
| `alt` + `v` | toggle floating |
| `alt` + `f` | toggle fullscreen |
| `alt` + `m` | minimize / restore |
| `alt shift` + `m` | toggle maximize |
| `alt` + `1`…`9` | switch workspace |
| `alt shift` + `1`…`9` | move window to workspace |
| `alt` + `h`/`j`, `alt` + `k`/`l` | cycle focus |
| `alt shift` + `h`/`j`, `alt shift` + `k`/`l` | swap with neighbour |
| `alt` + `enter` | spawn kitty (default; remap with `command = ...`) |
| `alt shift` + `q` | exit sora |

Binds can spawn programs: add `command = "<shell cmd>"` with
`action = "spawn"`; the child is pointed at sora's Wayland socket so it
joins this compositor.

Floating windows can be moved with `alt` + left-drag and resized with
`alt` + right-drag (near an edge the resize starts from that edge,
otherwise from the bottom-right; minimum 50×50). While a grab is active
pointer events stay compositor-only — clients see no motion or clicks.

Window state: clients may request maximized/fullscreen/minimized via
`xdg_toplevel`; sora applies them (maximized/fullscreen fill the tiling
zone, minimized windows are hidden and skip input) and mirrors the flags
to taskbars through `zwlr_foreign_toplevel_management_v1`.

## IPC

```
sora-cli workspaces          # "active=N count=M"
sora-cli workspace 2         # switch workspace
sora-cli focus next          # cycle focus
sora-cli activewindow        # focused window info
sora-cli version
```

## License

MIT — see [LICENSE](LICENSE).