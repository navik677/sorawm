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
    the user's Hyprland session, `wayland-info` connects to socket `sora-0`
- M1 — walking skeleton:
  - nested output advertised (wl_output + xdg-output, resize updates mode)
  - xdg-toplevel mapping with cascade placement, surface-tree rendering
    (incl. popups via PopupManager), damage tracking with full-frame clear
    on structural changes (fixes stale framebuffer garbage)
  - input routing: pointer motion/buttons and keyboard via Seat,
    click-to-focus + raise + activation
  - verified: `foot` renders inside sora (grim screenshot), clients
    connect/disconnect cleanly, fmt/clippy 0 warnings
  - NOTE: input (click/keys) not yet exercised manually; VT/QEMU runs pending

## Next

- M2 — dwindle tiling core:
  - container tree (master + directional splits), workspaces per output,
    floating windows, keybinds (focus/move/resize/swap), basic rules
  - verify input manually in the nested window (click focus, keys)
  - then: DRM/libinput backend behind a flag (verify on VT/QEMU)

## File map

- `Cargo.toml` — workspace root
- `crates/sora/src/main.rs` — entry point, event loop, input routing, rendering
- `crates/sora/src/state.rs` — compositor state, window map, protocol handlers, focus
- `.github/workflows/ci.yml` — fmt + clippy + build
- `PLAN.md` — this file