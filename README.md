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
animations, shell integration); M6 (polish / daily driver) is in progress.
`HANDOFF.md` records decisions, verified behaviour and known limitations;
`PLAN.md` the milestone breakdown.

Implemented so far:

- Dwindle tiling with per-workspace layouts, floating toggle, focus cycling
- Layer-shell (wlr-viewport style exclusive zones reserve space for bars)
- Foreign toplevels, both variants: `ext_foreign_toplevel_list_v1` (smithay)
  and `zwlr_foreign_toplevel_manager_v1` (for wlroots-style shells such as
  Quickshell), with title/app_id/activated tracking
- Session lock: `ext_session_lock_v1` server; lock screens render above
  everything, keybinds go inert, dead lock clients auto-unlock
- Idle inhibition: `zwp_idle_inhibit_manager_v1`
- Output management: `wl_output` v4 + `zxdg_output_manager_v1` v3
- Fractional scaling taken from the backend (HiDPI) and kept on resize
- Animations: spring-based map fade-in; damage-tracked GLES rendering
- Config hot-reload from `~/.config/sora/config.toml`
- IPC control socket in `$XDG_RUNTIME_DIR/sora.sock`, `sora-cli` frontend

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

[[bind]]
keys = "super shift"
key = "q"
action = "close"
```

Actions: `close`, `togglefloating`, `exit`, `focusnext`, `focusprev`,
`workspace` / `movetoworkspace` (with `arg` = workspace number).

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