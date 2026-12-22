# STATUS — sora

Bug and tech-debt tracker. Audit performed on **2026-12-20** against commit
`3c28afb`; all High and Medium items except the event-loop/state-test
follow-ups were fixed on **2026-12-22** (see commits below).

## Baseline checks

- `cargo fmt --all --check` — pass
- `cargo clippy --all-targets -- -D warnings` — pass (0 warnings)
- `cargo test` — 22/22 passed (`layout`: 13, `config`: 5, `anim`: 2,
  `zwlr_toplevel`: 2)
- `unsafe` blocks across workspace — 0

---

## High / User-visible bugs — fixed (2026-12-22)

- [x] **Off-by-one workspace switch in demo bar**
  (`examples/quickshell-sora-demo/shell.qml`) — sends `String(modelData)`.
  Commit `1536de8`.
- [x] **`FocusPrev` oscillates between two windows with 3+ open**
  (`state.rs`) — focus cycling now uses a stable order (layout tree order +
  floating windows sorted by id) instead of z-order. Commit `7f17fe0`.
- [x] **Maximized windows overlap layer-shell exclusive zones**
  (`state.rs`) — maximized uses the tiling zone rect (`area` with `area.loc`);
  fullscreen uses the full output rect; floating centering also respects
  `area.loc`. Commit `dbe76e6`.
- [x] **`move_focused_to_workspace` breaks floating, focus, and
  `workspace_focus`** (`state.rs`) — floating windows stay out of the layout
  tree, focus advances on the source workspace (or is cleared with proper
  deactivation), and `workspace_focus` is updated on both workspaces.
  Commit `5a7c2eb`.
- [x] **Potential panic in `layout::assign` on 1 px areas**
  (`layout.rs`) — tiny spans no longer call `clamp` with `min > max`; unit
  test added. Commit `3569af3`.
- [x] **Utility eviction leaks handles in `ext_foreign_toplevel_list`**
  (`state.rs`) — `remove_toplevel` is called for evicted windows.
  Commit `ce90325`.
- [x] **Manual modifier bitmask can desync or get stuck** (`main.rs`) —
  modifier state now comes from xkb via `keyboard.modifier_state()` /
  `input_intercept`, and is reset on focus loss; consumed keybinds also
  swallow their matching release. Commit `c85b218`.

---

## Medium bugs & robustness issues

- [x] **Unknown modifier typos silently bind bare keys** (`config.rs`) —
  binds with any unknown modifier token are dropped with a warning; test
  added. Commit `2996385`.
- [x] **Config hot-reload ignores changes to `workspaces`** (`main.rs` /
  `state.rs::set_workspace_count`) — growing appends workspaces; shrinking
  rehomes windows onto the last workspace, keeps floating state, and clamps
  the active workspace. Commit `c85b218`.
- [x] **Session lock edge cases** (`state.rs` / `main.rs`) — `unlock()`
  restores keyboard focus to the active window and resets
  `lock_surfaces_seen`; output resize reconfigures active lock surfaces.
  Commit `c85b218`.
- [x] **Partial damage submitted while full frame is cleared and redrawn**
  (`main.rs`) — full frame rect is submitted, matching the full clear/draw.
  Commit `c85b218`.
- [ ] **Idle loop polls at ~500 Hz** (`main.rs`) — still `sleep(2ms)` per
  frame. Fix: migrate the loop to `calloop` (Wayland socket, IPC listener,
  winit source, timer).
- [x] **IPC read can block the main loop** (`ipc.rs`) — connections are now
  non-blocking and buffered in a pending queue until newline/EOF/timeout.
  Commit `c85b218`.
- [x] **Keybind release events still leak to clients** (`main.rs`) —
  consumed presses are tracked and their releases swallowed.
  Commit `c85b218`.
- [x] **`switch_workspace` can refocus a minimized window** (`state.rs`) —
  restored focus skips minimized/utility entries. Commit `7f17fe0`.

---

## Low / Code quality & tech debt

- [x] **Swapped boolean parameter order between window-state APIs** —
  replaced with a typed `WindowStates` struct (`state.rs`,
  `zwlr_toplevel.rs`). Commit `fe0e0a5`.
- [x] **Unnecessary `.clone()` of subtrees in `layout::remove_at`** — moved
  with `std::mem::replace`. Commit `3569af3`.
- [x] **Verbose `WindowEntry` reconstruction in `focus_window`** — entry is
  mutated in place and pushed back. Commit `7f17fe0`.
- [x] **Duplicate surface lookup** in `title_changed` / `app_id_changed` —
  reuses `window_index_by_surface`. Commit `fe0e0a5`.
- [x] **Stale milestone comments** — cleaned in `layout.rs`, `state.rs`,
  `main.rs`. Commits `3569af3`, `7f17fe0`, `c85b218`.
- [ ] **Large functions/files**: `main.rs::run()` (~620 lines) and
  `state.rs` (~1,400 lines) would benefit from splitting rendering, input,
  and protocol handlers as features grow.
- [ ] **Unit test coverage**: `zwlr_toplevel.rs` has tests now; `state.rs`
  focus/workspace/utility logic and `ipc.rs` still lack direct unit tests.
- [x] **Minor**: `serial` uses `wrapping_add(1)`; `SORA_RENDER_DEBUG` is
  resolved once per run. Commit `fe0e0a5`.

## Follow-up fixes and features (2026-12-22)

- [x] Pointer focus coordinates are surface-local for popups/subsurfaces;
  layer hit-test order matches render order (`d3030b4`).
- [x] Layer-shell keyboard interactivity (Exclusive/OnDemand focus, click
  isolation above windows, restore focus on layer destroy) (`56b1ae1`).
- [x] IPC `subscribe` event stream for workspace/active-window changes
  (`0b4227d`).
- [x] Popup grab tracking (outside-click/Escape dismissal) and
  `reposition_request` handling (`afa59ea`). Full seat-grab semantics are
  still simplified (no custom pointer/keyboard grab forwarding).
