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
- M2 step 2 — layout wired into the compositor (ids, apply_layout with xdg
  configure, sync on map/unmap/resize, focus follows layout) + fix of the
  `draw_render_elements` scale argument. Commit `95dac13`. Tile dst rects
  verified on screen; client texture content still broken (known issue).

## Next

- M2 step 3 — workspaces per output (switch, move window); step 4 keybinds;
  step 5 floating toggle.
- IN PARALLEL: fix the surface-texture rendering artifact (see below),
  it blocks visual QA of everything.
- Then M3 (config + IPC), M4 (effects), M5 (Quickshell), M6 (polish).

## Known issue: client surfaces render partially (BLOCKER for visual QA)

Symptom: a mapped xdg client (foot, alacritty) shows only its first text row
plus a pure-black rectangle; other regions show the clear color. Present
since M1 (misread as "terminal background" in early crops).

Facts established (do not re-derive):

- `draw_solid` on the same frame works (verified with a temp green rect):
  frame/clear/submit path is fine; the bug is in texture import or sampling.
- Element dst rects became correct after fixing the `draw_render_elements`
  scale argument (commit `95dac13`); content is still partial.
- Element dump for one foot (9 elements: toplevel + 8 subsurfaces forming a
  frame: top bar 906x26, four edge strips, three 26x26 corners): main element
  geometry (0,0,1359,1680) physical, `src` (0,0,906,1120) BufferCoords,
  `buffer_size` 906x1120 logical, view src==dst, offsets sane.
- foot commits continuously (~7 commits per surface in 4 s): no
  wl_buffer.release deadlock.
- `Transform::Flipped180` in `renderer.render` is correct for the winit
  backend (Normal flips the image vertically).
- Scale bisect: artifact persists at internal scale 1.0 as well.
- Black region == buffer logical size rendered 1:1 before the scale fix;
  after the fix dst is right but texture content is still row-0 + zeros,
  which looks like a partial/failed GL upload or a src-rect mismatch
  (`src` in BufferCoords appears unscaled while `buffer_scale` handling
  in `WaylandSurfaceRenderElement::src()` may assume the buffer is
  logical-sized).

Probe results (all with `crates/test-client`, a minimal wl_shm+xdg client):

- P1 single 200x150 commit: renders FULLY. Texture path OK.
- P2 five same-size buffer rotations: FULLY. Not the update path.
- P3 resize to 400x300: FULLY. Not the resize path.
- P4 wl_surface.damage on every commit: FULLY. Not the damage path.
- P5 one subsurface child at offset: FULLY. Not subsurfaces per se.
- foot 1.27 log reveals: "no decoration manager available - using CSDs
  unconditionally" -> foot draws its window frame (top bar, edges, corners
  = the 9/10 surfaces in its tree) as client-side decorations.
- CAVEAT: tracing to a redirected file is block-buffered; logs truncated on
  SIGTERM. Use stderr or flush before concluding anything from logs.

Remaining suspects: foot CSD commit pattern (buffer_delta + frequent partial
damage on child surfaces), or something in our commit/damage bookkeeping for
subsurfaces. Next probes: replicate CSD-like child commits with buffer_delta
and partial damage; or implement zxdg_toplevel_decoration_v1 (ServerSide) to
make foot stop using CSD and see if it renders fully.

Suggested next probes (in order):

1. Tiny test client committing one solid-color shm buffer (no subsurfaces,
   no resize): isolates foot/subsurface complexity from the texture path.
2. If the solid buffer renders fine: suspect the 8 subsurfaces / frame
   surfaces of foot overlapping; render only elements with area > threshold.
3. Inspect `build_texture_mat` + `y_inverted` for shm textures and the
   `src` BufferCoords units (buffer pixels vs logical pixels).
4. Compare with niri's render loop (same smithay version family).

## File map

- `Cargo.toml` — workspace root
- `crates/sora/src/main.rs` — entry, event loop, input routing, rendering
- `crates/sora/src/state.rs` — compositor state, window map, protocol handlers, focus
- `crates/sora/src/layout.rs` — dwindle tree (pure logic + tests) [M2]
- `.github/workflows/ci.yml` — fmt + clippy + build
- `HANDOFF.md` — this file
- `PLAN.md` — pointer to roadmap + handoff