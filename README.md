# sora

A tiling Wayland compositor inspired by Hyprland, written in Rust on top of
[smithay](https://github.com/Smithay/smithay).

Goals:

- Dwindle-style tiling (master window + directional splits), like Hyprland
- Animations and transparency via a custom GLES render pipeline
- First-class Quickshell integration (layer-shell, foreign-toplevel-management,
  output-management, session-lock) plus a hyprctl-like IPC socket

## Status

M0 (foundation) is done: the compositor compiles and runs nested via the winit
backend, accepts Wayland clients and renders frames. See `PLAN.md` for the
full roadmap and progress.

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

## Running (nested, for development)

```
./target/debug/sora
```

A window appears inside your current session. Point Wayland clients at it:

```
WAYLAND_DISPLAY=sora-0 <app>
```

Logs default to `info`; override with `RUST_LOG`, e.g. `RUST_LOG=sora=debug`.

## License

MIT — see [LICENSE](LICENSE).