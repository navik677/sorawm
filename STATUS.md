# STATUS — sora

Snapshot of known bugs, edge cases, and technical debt from the code audit
performed on **2026-12-20** against commit `3c28afb`.

## Baseline checks

- `cargo fmt --all --check` — pass
- `cargo clippy --all-targets -- -D warnings` — pass (0 warnings)
- `cargo test` — 18/18 passed (`layout`: 12, `config`: 4, `anim`: 2)
- `unsafe` blocks across workspace — 0

---

## High / User-visible bugs

- [ ] **Off-by-one workspace switch in demo bar** (`examples/quickshell-sora-demo/shell.qml:84-88`)
  - Sends `String(modelData + 1)` to `sora-cli workspace`, while IPC (`crates/sora/src/ipc.rs:80-83`), `Sora::switch_workspace` (`crates/sora/src/state.rs:441`), and `bar.activeWorkspace === modelData` are all 0-based.
  - Impact: clicking button `1` switches to workspace 2; clicking the last workspace button is out of range and silently ignored.
  - Fix: pass `String(modelData)`.

- [ ] **`FocusPrev` (`Alt+H` / `Alt+J`) oscillates between two windows with 3+ open** (`crates/sora/src/state.rs:398-418`)
  - `cycle_focus` iterates over `self.windows` (z-order), and `focus_window` moves the focused window to the **end** of `self.windows`.
  - Impact: with z-order `[A, B, C]` and focus on `C`, `-1` picks `B` (`[A, C, B]`), the next `-1` picks `C` (`[A, B, C]`), leaving `A` unreachable via `FocusPrev`.
  - Fix: cycle over a stable order (e.g. `WindowId` order or layout tree order + floating list) instead of mutating z-order.

- [ ] **Maximized windows overlap layer-shell exclusive zones** (`crates/sora/src/state.rs:864-866`)
  - `apply_layout` places maximized/fullscreen windows at `Point::from((0, 0))` with size `area.size` instead of `area.loc`.
  - Impact: with a 36 px top bar (`area.loc = (0, 36)`), a maximized window renders underneath the bar and leaves a 36 px gap at the bottom.
  - Fix: use `area` (`area.loc`, `area.size`) for maximized windows; for fullscreen, use the full output rect explicitly.

- [ ] **`move_focused_to_workspace` breaks floating, focus, and `workspace_focus`** (`crates/sora/src/state.rs:742-768`)
  - Inserts floating windows into the target workspace's dwindle layout tree (does not check `entry.floating`).
  - Leaves `self.focused` and keyboard focus pointing at the window that moved to another workspace.
  - Does not update `self.workspace_focus` for the source or target workspace.
  - Fix: preserve floating state outside the layout tree, clear or advance focus on the source workspace, and update `workspace_focus`.

- [ ] **Potential panic in `layout::assign` on 1 px areas** (`crates/sora/src/layout.rs:288, 295`)
  - `clamp(1.0, aw as f32 - 1.0)` (and the vertical equivalent for `ah`) panics when `aw <= 1` or `ah <= 1` because `min > max`.
  - Fix: guard tiny areas (`aw < 2` / `ah < 2`) before clamping, and add a unit test.

- [ ] **Utility eviction leaks handles in `ext_foreign_toplevel_list`** (`crates/sora/src/state.rs:810-830`)
  - `evict_utility_windows` closes and removes `entry.zwlr` from `zwlr_toplevel`, but never calls `self.foreign_toplevel.remove_toplevel(&entry.foreign)`.
  - Impact: evicted 1×1 helper windows remain visible to `ext_foreign_toplevel_list` clients until the client disconnects.
  - Fix: remove `entry.foreign` alongside `entry.zwlr`.

- [ ] **Manual modifier bitmask can desync or get stuck** (`crates/sora/src/main.rs:377-390`)
  - `held_mods` is tracked manually via left/right key press/release instead of reading xkb's `ModifierState`.
  - Impact: holding both Left and Right Alt and releasing Left Alt clears `MOD_ALT` while Right Alt is still held; losing focus in the nested window while a modifier is held leaves it stuck.
  - Fix: derive held modifiers from `keyboard.modifier_state()` (or clear `held_mods` on focus loss) and track left/right keys independently if keeping a bitmask.

---

## Medium bugs & robustness issues

- [ ] **Unknown modifier typos silently bind bare keys** (`crates/sora/src/config.rs:241`)
  - `keys.split_whitespace().filter_map(modifier)` drops unrecognized names, so `keys = "supper"` with `key = "q"` becomes a bare `q` bind for `Close`.
  - Fix: reject/drop the bind with a warning if any modifier token is unknown.

- [ ] **Config hot-reload ignores changes to `workspaces`** (`crates/sora/src/main.rs:464-474`)
  - Reloading updates `state.config`, propagates `gap`, and marks `layout_dirty`, but does not resize `state.layouts` or `state.workspace_focus`.
  - Fix: grow (or safely handle shrinking) `layouts` and `workspace_focus` when `config.workspaces` changes.

- [ ] **Session lock edge cases on `unlock` and `Resized`** (`crates/sora/src/state.rs:1244-1252`, `crates/sora/src/main.rs:284-302`)
  - `unlock()` clears `lock_surfaces` and sets `locked = false`, but does not restore keyboard focus to the active window or reset `lock_surfaces_seen = false`.
  - Window resize while locked does not reconfigure active `lock_surfaces`.

- [ ] **Partial damage submitted while full frame is cleared and redrawn** (`crates/sora/src/main.rs:517-548, 656-660, 785`)
  - The frame is always cleared completely and all elements are drawn over `[full]`, yet `backend.submit(Some(&[damage]))` submits the partial `damage` rect.
  - Impact: when a window moves, unmaps, or flips focus without `full_damage`, stale pixels can persist outside `damage` on the parent compositor.
  - Fix: either submit `[full]` to match the full draw pass, or implement true per-region damage tracking.

- [ ] **Idle loop polls at ~500 Hz** (`crates/sora/src/main.rs:541-548`)
  - `std::thread::sleep(2ms)` wakes ~500 times/s to run `stat()` on config, `prune_dead()`, `ipc.poll()`, and `accept_and_dispatch()`.
  - Fix: migrate the event loop to `calloop` (Wayland socket, IPC listener, winit source, and timer).

- [ ] **IPC read can block the main loop** (`crates/sora/src/ipc.rs:55-70`)
  - Each accepted connection uses a blocking `read_timeout(200ms)` and a single 1024-byte `read()` call.
  - Impact: a client that connects and delays sending stalls the entire compositor frame loop for up to 200 ms.
  - Fix: handle IPC sockets non-blockingly via `calloop` or non-blocking buffered reads.

- [ ] **Keybind release events still leak to clients** (`crates/sora/src/main.rs:398-405`)
  - Press events consumed by keybinds return early, but the matching key release is still forwarded to the focused client.

- [ ] **`switch_workspace` can refocus a minimized window** (`crates/sora/src/state.rs:463-482`)
  - Restores `workspace_focus[index]` without checking `!entry.minimized && !entry.utility`.

---

## Low / Code quality & tech debt

- [ ] **Swapped boolean parameter order between window-state APIs** (`crates/sora/src/state.rs:555-561, 1217-1225`)
  - `set_window_states(id, maximized, fullscreen, minimized)` vs `zwlr_set_window_states(id, maximized, minimized, fullscreen)`. Currently mapped correctly at the call site, but error-prone; consider a small struct.
- [ ] **Unnecessary `.clone()` of subtrees in `layout::remove_at`** (`crates/sora/src/layout.rs:220, 224`) — can move the sibling with `std::mem::replace`.
- [ ] **Verbose `WindowEntry` reconstruction in `focus_window`** (`crates/sora/src/state.rs:336-358`) — remove, set `entry.dirty = true`, push back.
- [ ] **Duplicate surface lookup** in `title_changed` / `app_id_changed` (`crates/sora/src/state.rs:1040-1070`) — reuse `window_index_by_surface`.
- [ ] **Stale milestone comments**:
  - `crates/sora/src/layout.rs:7-9` (`#![allow(dead_code)]`, "not wired into the compositor event loop yet")
  - `crates/sora/src/state.rs:88` (orphaned doc comment from removed `sent_sized_configure`)
  - `crates/sora/src/state.rs:988` ("arrive with the tiling work in M2")
  - `crates/sora/src/main.rs:3-4` ("M1: ... Tiling arrives in M2")
  - `HANDOFF.md` `Next` section previously listed polish parts 1–3 instead of 1–6 (updated alongside this file).
- [ ] **Large functions/files**: `main.rs::run()` (~620 lines) and `state.rs` (1,380 lines) would benefit from splitting rendering, input, and protocol handlers as features grow.
- [ ] **Unit test coverage**: add unit tests for `state.rs` (focus cycling, workspace move, utility eviction, maximized rect), `ipc.rs`, and `zwlr_toplevel.rs`.
- [ ] **Minor**: `serial += 1` (`state.rs:190`) can use `wrapping_add(1)`; `SORA_RENDER_DEBUG` env var is checked per window per frame (`main.rs:564`).
