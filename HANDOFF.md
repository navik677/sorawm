# HANDOFF — sora

Operational document for this repo: working rules, decisions, progress and
file map. The roadmap (milestones M0–M6) lives in
`/home/ona/.opencode/plan/sora-plan.md`.

## Working rules

- **Commit after every completed step, absolutely no exceptions** (user
  instruction, 2026-12-19). A step = one validated unit of work: build +
  `cargo fmt` + `cargo clippy` green before the commit.
- Never push.
- Keep this file updated after each step: done / next / file map.
- Build and run validators after every change; fix errors before reporting done.
- Docs and commit messages in English; conversation in Ukrainian.

## Decisions

- Stack: Rust + smithay 0.7.x, custom GLES renderer for effects (niri-style).
- Tile model: dwindle like Hyprland.
- License: MIT. Blur / Xwayland / xdg-desktop-portal: backlog, not MVP.
- Dev loop: nested (winit) backend inside the user's Hyprland session;
  screenshots via `grim` (Hyprland implements wlr-screencopy).
- Toolchain: rustup in `~/.cargo/bin` (no sudo on this machine).

## Done

- M0 — foundation: workspace, MIT license, CI, nested skeleton (event loop,
  client accept, clean exit). Commit `7459780`.
- M1 — walking skeleton: nested output (wl_output + xdg-output), toplevel
  mapping with cascade placement, surface-tree rendering (popups via
  PopupManager), damage tracking with full-frame clear on structural changes,
  pointer/keyboard routing via Seat, click-to-focus + raise + activation.
  Verified: foot renders inside sora (grim screenshot). Commit `8ab5a9f`.
- M2 step 1 — `layout.rs`: pure dwindle engine (splits with orientation and
  ratio, insert-next-to-focus, remove with collapse, swap, focus cycling,
  proportional geometry assignment), 10 unit tests, `cargo test` in CI.
  Commit `ff4ec4a`.

## Next

- M2 step 2 — wire layout into the compositor:
  - map windows into the layout, apply tile rects on map/layout change,
    keybinds come in step 4
- M2 steps 3–5 — workspaces per output, keybinds, floating toggle.
- Then M3 (config + IPC), M4 (effects), M5 (Quickshell), M6 (polish).

## File map

- `Cargo.toml` — workspace root
- `crates/sora/src/main.rs` — entry, event loop, input routing, rendering
- `crates/sora/src/state.rs` — compositor state, window map, protocol handlers, focus
- `crates/sora/src/layout.rs` — dwindle tree (pure logic + tests) [M2]
- `.github/workflows/ci.yml` — fmt + clippy + build
- `HANDOFF.md` — this file
- `PLAN.md` — pointer to roadmap + handoff