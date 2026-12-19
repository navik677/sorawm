# PLAN — sora

Roadmap lives in `/home/ona/.opencode/plan/sora-plan.md`. This file tracks
progress (done / next / file map) so work survives context compaction.

## Decisions

- Stack: Rust + smithay 0.7.x, custom GLES renderer for effects.
- Tile model: dwindle like Hyprland.
- License: MIT. Blur / Xwayland / portal: backlog, not MVP.

## Done

- M0 — foundation:
  - cargo workspace (`crates/sora`), MIT license, CI workflow
  - nested (winit) backend skeleton: Wayland event loop, client accept,
    frame clear, clean exit on window close
  - verified: compiles clean (fmt/clippy 0 warnings), runs nested under
    Plasma, `wayland-info` connects to socket `sora-0`

## Next

- M1 — walking skeleton:
  - render xdg-toplevel surface trees at compositor-controlled positions
  - damage tracking (idle when nothing changed)
  - input routing: keyboard to focused surface, pointer motion/buttons via Seat
  - click-to-focus (keyboard + pointer focus, activated state)
  - then: DRM/libinput backend behind a flag (verify on VT/QEMU)

## File map

- `Cargo.toml` — workspace root
- `crates/sora/src/main.rs` — entry point, event loop, protocol handlers (M1: split into modules)
- `.github/workflows/ci.yml` — fmt + clippy + build
- `PLAN.md` — this file