# STATUS — sora

Snapshot of bugs, features, tests and open debt. The 2026-12-20 audit is
fully closed as of **2026-12-22**. Current version: **0.3.0** (alpha).

## Verification baseline

- `cargo fmt --all --check` — pass
- `cargo clippy --all-targets -- -D warnings` — pass (0 warnings)
- `cargo build` — pass
- `cargo test` — 231 passed, 1 ignored (the `frame_time` benchmark) (layout, config, anim, state, ipc, xwayland,
  session lock, and render pixel tests on a surfaceless EGL context; the
  latter skip themselves where EGL is unavailable)
- `cargo build --release` — pass
- `unsafe` in the compositor — 0; `sora-lock` and `sora-wallpaper` use it for PAM and libc calls (smithay/wayland crates encapsulate theirs)
- Test harness: `crates/sora/src/test_support.rs` connects a real
  `wayland-client` thread through a `UnixStream` pair to a headless
  `Display<Sora>` (toplevels + `zwlr_layer_shell_v1` surfaces).

## Parity work (branch `shell-parity`, from 2026-12-23)

Goal: nothing missing for someone coming from illogical-impulse, Caelestia or
Noctalia. Every row of `docs/PARITY.md` is done or decided; what is
left is below. One commit per feature; not pushed, not merged.

### Decisions

- Idle, night light and the overview live in the compositor: they must work
  without the shell, and only sora can do them without copying every frame.
- Everything else is a part of `sora-shell`.
- The night light is a shader pass and no gamma table: it can be tested nested, needs
  no `unsafe`, and costs one full-screen copy only while it is on.
- polkit: tested with a stand-in for the agent, never with the real one, which would have taken
  over questions of the running session.
- Screenshots: the shell shows a picture made by `grim` and cuts it itself, so region, window, drawing
  and colour need no further program. Text recognition is untested here: `tesseract` is not installed.
- The primary key of the shipped binds stays Alt, although people from the other three are used to
  Super: the documentation in four languages and everybody's habits build on it. Settings > KEYBINDS changes it.
- Configurations of other programs are only changed on request (`sora-wallpaper apps on NAME`), never by
  a theme change. KDE's own `kdeglobals` is left alone. foot before 1.26 is refused: other section names.
- Overview: windows have square corners in it, workspaces no numbers (the compositor draws no text).
- Gestures: only tested with made-up events. `pinch` is a command of the user's config, never of a preset.
- Wi-Fi with a wrong password was tested with a made-up network, VPN and hidden networks with a real NetworkManager without devices.
  A VPN that asks for a password needs it saved in NetworkManager: the shell does not ask.
- The privacy sign knows what goes through PipeWire: a program that opens the camera device itself, or records through
  `wlr-screencopy` like `wf-recorder`, is not told.
- Fingerprint: the waiting and retrying is tested, a real sensor is not (nobody is enrolled here).
- Screen sharing: the dialog was tested, the whole way through xdg-desktop-portal-wlr was not: it needs dmabuf, which only the native
  session offers.
- **Several screens** (`screens.rs`): the fields of `Sora` are the current screen, the others wait in `Sora::screens` and are swapped in to be
  laid out and drawn. Checked nested with `SORA_NESTED_SCREENS=2` and unit tests. **Not checked: everything in `drm.rs`** (a second CRTC, hotplug,
  a display that is unplugged while it is the only one, VT switches): the rule was never to use `--drm`. Try it with a cable before a release.
- **Chat**: `Chat.qml` talks through `curl -K -` (key and words on stdin, never in arguments) and turns Markdown into escaped `StyledText`
  itself: Qt's own importer would load pictures from the network. Checked with a made-up server; not with a real one.
- `[idle]` is off without a config: an update must not start to lock or suspend
  a running setup. New users get it from `examples/config.gruvbox.toml`.
- The screen is turned off through KMS only in a native session; nested it turns
  black. **Not tested on real hardware.**

### Packages to install by hand (none was installed)

| Package | For |
|---|---|
| `tesseract` + `tesseract-langpack-*` | text recognition in screenshots |
| `zbar` | QR codes in screenshots |
| `songrec` | which song is playing |
| `translate-shell` | translations without a chat model |
| `wvkbd` | on-screen keyboard |
| `adw-gtk3-theme` | GTK 3 programs in the colours of the wallpaper |

### Never tried for real

- **Everything in `drm.rs` for several displays**: a second CRTC, plugging in and out, unplugging the only
  one, VT switches, the screen going off through KMS. Read twice; that found a search for displays that could
  wait forever for a frame. The first thing to try, with a cable, before a release.
- A touchpad, a touch screen, a fingerprint, a real password question of polkit, a real suspend.
- Screen sharing from a browser through xdg-desktop-portal-wlr.
- `ddcutil`, `songrec`, `trans`, `wvkbd`, `tesseract`, `zbarimg` and a model server: stand-ins only.
- https calendars; the GPU load on AMD; the wlcs gate (no binary here).

### Known and left

- The overview has no workspace numbers (the compositor draws no text).
- The lists in the right panel (networks, devices, VPN) need the pointer.
- Qt warns of a "polish loop" when the sound mixer unfolds; nothing is seen of it.
- Surfaces of one plain colour are still rounded with the wallpaper behind them.
- ext-workspace and ext-image-copy-capture: decided for later, see `docs/PARITY.md`.

## Audit fixes (2026-12-20 findings, resolved 2026-12-22)

- [x] Demo bar workspace off-by-one; focus cycling z-order oscillation;
  maximized overlapping bars / fullscreen geometry; `movetoworkspace`
  floating/focus/workspace memory; layout tiny-area panic; utility eviction
  foreign handle leak; manual modifier desync + consumed key releases;
  unknown modifier binds; config reload workspace resize; lock unlock/resize
  edge cases; full-frame damage submission; non-blocking IPC; minimized
  workspace refocus; typed `WindowStates`, subtree clones, surface lookup,
  stale comments, serial wrapping, render-debug lookup, `zwlr_toplevel` tests.

## Daily-driver milestone (2026-12-22)

### 1. calloop event loop
- [x] Main loop migrated from 2 ms polling sleep to `calloop` (`8c642eb`):
  - winit `WinitEventLoop` registered as a calloop `EventSource`
  - Wayland listening socket (`Generic<ListeningSocket>`) and display
    poll fd (duplicated `OwnedFd` via `Generic`) as sources
  - IPC listener + every accepted connection as calloop `Generic` sources
    (connection buffer in `RefCell`, subscribe streams retained in server)
  - `notify` inotify watcher bridged through a calloop channel (mtime
    fallback only if the watcher is unavailable)
  - 1 Hz calloop `Timer` for housekeeping (utility eviction, popup cleanup,
    locker cleanup); animation frames use a dispatch timeout of one output
    refresh only while springs run, otherwise epoll blocks indefinitely
- [x] Modules split: `app.rs` (state/tick/reload/autostart), `input.rs`,
  `render.rs`, `ipc.rs`, `state.rs`, `config.rs`.

### 2. XDG / layer-shell / popups
- [x] Full `xdg_popup` seat grabs via smithay `PopupGrab`,
  `PopupKeyboardGrab`, `PopupPointerGrab` (`b4dc7c8`): keyboard + pointer
  grabbed, outside clicks dismissed by the pointer grab, Escape releases
  the chain; nested grabs stack in `PopupManager`; `reposition_request`
  updates geometry/positioner and sends `repositioned`.
- [x] Layer-shell exclusive zones: smithay arrange handles multiple
  bars/docks sequentially; tiling zone uses `area.loc`/`area.size`
  (verified by the headless protocol test with top 30 px + bottom 40 px
  bars → zone `(0,30) 1000x730`, tiled/maximized use it, fullscreen uses
  full output). Keyboard interactivity (`Exclusive`/`OnDemand`) and click
  isolation implemented.
- [x] Foreign toplevels: `ext_foreign_toplevel_list_v1` and
  `zwlr_foreign_toplevel_manager_v1` v3 keep titles/app ids/activated and
  window states in sync; `activate`/`close`/state setters forwarded;
  tested via commands in IPC/state tests and existing wlcs gate.

### 3. Config & autostart
- [x] `config.example.toml` root example (fully commented).
- [x] `[autostart] exec-once = [...]` (also top-level `exec-once`),
  spawned once at startup with `WAYLAND_DISPLAY` pointing at sora.
- [x] `[[monitor]]` (name/width/height/refresh/scale/x/y): applied to
  output mode, scale, location; winit window requests configured size and
  re-applies on hot-reload.
- [x] `[input.keyboard]` (`layout`, `variant`, `options`,
  `repeat_rate`, `repeat_delay`) passed to xkb (`XkbConfig`) and hot-swapped
  with `set_xkb_config`; `[input.touchpad]`/`[input.mouse]`
  (`natural_scroll`, `tap_to_click`, `accel`) parsed; natural scroll applied
  to pointer axis events per source (Finger = touchpad, other = mouse).
- [x] `[decoration]`: `border_width`, `border_active`, `border_inactive`,
  `background` (`#rrggbb` / `#rrggbbaa`), hot-reloaded in render.
- [x] `[[window_rule]]`: `app_id` (case-insensitive exact), `title`
  (case-insensitive substring), `floating`, `workspace`, `opacity`,
  `width`, `height`; applied on first commit once client metadata arrives.

### 4. Quickshell demo shell
- [x] `examples/quickshell-sora-demo/shell.qml`: warm Gruvbox/amber bottom
  bar driven by `sora-cli subscribe` (with `SplitParser` and auto-restart):
  clickable tags on the left (active highlighted, occupied marked, using
  the `tags` line), date/time in the center (`04 Nov   23:20`), and
  CPU / MEM / BRI / VOL / WLAN stats on the right. Matching warm config in
  `examples/config.gruvbox.toml`.

### 5. Tests & docs
- [x] Direct state.rs tests (focus cycle, workspace move/floating/focus
  memory, window rules, layer-shell exclusive zones + max/fullscreen
  geometry) and ipc.rs tests (command responses/state changes, subscribe
  event lines + broadcast) through a headless real Wayland client harness.
- [x] READMEs (EN/UK/JA/ES) updated with new config, calloop loop, popup
  grabs, layer-shell behaviour, autostart and the event-driven demo shell.

## Tiling bugfixes (2026-12-22)

- [x] Focus advances to the next visible window when the focused window
  closes/unmaps (`prune_dead`), instead of leaving no focus; dead workspace
  focus entries are cleared.
- [x] Minimizing a tiled window frees its tile (other windows expand),
  advances focus, and restoring re-inserts it into the dwindle tree.
  `toggle_minimized` no longer refocuses a just-minimized window.
- [x] Floating windows honour maximize/fullscreen (fill zone/output) and
  restore their previous floating rect afterwards; dragging max/fullscreen
  floating windows is ignored.
- [x] `togglefloating` (keybind + IPC) centers within the real tiling zone
  (respects bars/exclusive zones) instead of the whole output.
- [x] Switching to a workspace whose remembered focus is missing falls back
  to its first visible window.
- [x] Taskbar/toplevel activation of a window on another workspace switches
  to that workspace first, and restoring minimized windows uses a fresh
  window index.
- [x] Utility eviction clears stale `workspace_focus` entries and chooses
  the next focus in stable focus order.
- [x] Layout gap handling keeps windows inside tiny areas when the gap is
  larger than the area; added regression tests (37 tests total).
- [x] **Kitty/overlap regression**: tiled windows that report `maximized`
  (e.g. kitty restoring `"window-state": "maximized"` from its cache) keep
  their tiled geometry instead of all covering the whole tiling zone;
  maximized geometry override applies only to floating windows. Maximized
  state is still tracked/mirrored to taskbars and clients. Every configure
  now carries a real non-zero size (set_window_states no longer sends a
  0×0 configure before the first layout pass). Hidden-workspace moved
  windows get their actual target tile size in the initial configure.
  Regression test covers two maximized tiled windows staying side-by-side.

## Native session backend (2026-12-22)

- [x] `drm.rs` + `sora --drm` / `SORA_BACKEND=drm`: libseat session, primary
  DRM device via udev, GBM/EGL rendering (GbmGlesBackend + GpuManager),
  `DrmOutputManager`/`DrmOutput` scanout with page-flip/VBlank handling,
  libinput keyboard/pointer/touchpad-axis input, session pause/resume,
  renderer abstraction (`RenderBackend::Winit` / `RenderBackend::Drm`),
  shared calloop sources (DRM notifier, session notifier, libinput).
- [x] Packaging: `packaging/sora-session.sh`,
  `packaging/sora-session.desktop` (Wayland session entry).
- [x] Runs on real hardware: the owner's laptop, eDP-1 at 2880x1800, 120 Hz,
  scale 1.5, with Xwayland and dmabuf clients (session log, 2026-12-22).
- [ ] Other GPUs, multi-GPU; several displays and hotplug on real hardware.

## Daily-driver protocol pack (2026-12-22)

- [x] `zwlr_screencopy_v1` (shm, v2) — `screencopy.rs`: offscreen GLES
  render + `ExportMem` readback into client `wl_shm` buffers; full output
  and region capture, `copy_with_damage`, flags/timestamps. Verified with
  `grim` inside nested sora (full and `-g` region match the outer screenshot).
- [x] Clipboard/selection: `zwp_primary_selection_device_manager_v1`,
  `zwlr_data_control_manager_v1`, `ext_data_control_manager_v1`; selection
  focus follows keyboard focus (`set_data_device_focus`/`set_primary_focus`).
- [x] `xdg_activation_v1` token activation (raise, workspace switch, restore
  minimized; regression test).
- [x] `wp_fractional_scale_v1` + `wp_viewporter` preferred-scale updates.
- [x] `ext_idle_notify_v1` (v2) with input activity + idle-inhibitor
  semantics (`idle_notify.rs`, `Sora::mark_activity`, `tick_idle_notify`).
- [x] `wp_cursor_shape_v1`.
- [x] XWayland: automatic `Xwayland` spawn, X11WM, tiled/floating X11
  windows, override-redirect handling, window rules/states/close,
  `DISPLAY` env for spawned commands, Wayland↔X11 clipboard/primary
  bridging, `FocusTarget`/`PointerTargetFocus` keyboard focus; verified
  with `xdpyinfo` + `xmessage` in nested sora.

## Daily-driver polish (2026-12-22)

- [x] `[appearance]` config (`d6c1434`): `border_width`, `border_radius`,
  `active_border_color`, `inactive_border_color`, `opacity`,
  `blur_enabled`, `blur_radius`, `blur_passes`, `gaps_in`, `gaps_out` with
  legacy `[decoration]` / `[general] gap` fallback, inner/outer gaps in
  `layout.rs`, hot-reload wiring.
- [x] GLES eye candy (`46ebc4e`): custom GLES scene with background layer
  rendered offscreen, Dual Kawase down/up blur passes, rounded-corner SDF
  corner masking, rounded SDF active/inactive borders, floating shadows,
  global window opacity scaling; shared by winit, DRM (`SceneElement`
  custom element) and screencopy readback. Verified visually in a headless
  cage screenshot with a gradient wallpaper + translucent foot window.
- [x] Layout modes + tags IPC (`2709910`): per-workspace `spiral` (dwindle,
  default), `master` (60% master + stacked right column) and `grid`
  layouts; `[general] layout` default, `layoutnext` action (default alt+r);
  IPC `tags` (active/occupied/layout/count), `layout [name|next]`,
  `tag` / `movetotag` aliases, broadcast of tags line; 48 tests.
- [x] Warm theme + docs: `examples/quickshell-sora-demo/shell.qml` redesigned
  into the amber/Gruvbox bottom bar, `examples/config.gruvbox.toml` added,
  `config.example.toml` documents `[appearance]` + layouts, READMEs in
  EN/UK/JA/ES updated.
- [x] Render/window bugfixes (2026-12-22):
  - `zxdg_decoration_manager_v1` / `XdgDecorationHandler` forces
    `Mode::ServerSide` (no CSD titlebars); tiled xdg states
    (`TiledLeft/Right/Top/Bottom`) make clients fill the tile exactly.
  - Window surface placement compensates for xdg `geometry.loc`, so content
    and the SDF frame share the same rect (no bottom gap).
  - Background/offscreen renders use `Transform::Normal` (fixed Y-flip),
    sharp background stays outside windows and the blurred copy is drawn
    only inside each rounded window rect; border smoothstep fixed.
  - Blur/offscreen/shader failures log once and fall back to sharp
    background / plain compositor path; `SceneElement::draw` also falls back
    to `draw_plain`, so DRM never commits an empty/black frame.
- [x] Compatibility regression (nested headless cage, software GLES):
  reviewed screenshots for the Quickshell warm bar (tags 1–5 with active /
  occupied states, centered `22 Dec 16:25`, CPU/MEM/BRI/VOL/WLAN stats),
  foot terminal (rounded corners, amber border, translucent blurred
  wallpaper), Firefox (dmabuf client renders full UI, no black screen),
  and mpv (`wlshm` window + `--vo=tct` TUI playback inside foot). `sora`
  logs showed 0 WARN/ERROR lines; the live session log also has 0
  WARN/ERROR lines with dmabuf imports succeeding. DRM/KMS output path was
  updated to the new `SceneElement` render element and compiles, but still
  requires real-hardware verification.
- [x] Audit of `c0b2a55..202a2a3` (2026-12-22): masks/shadow/blur edges,
  lock-screen focus, popup frame callbacks, tiny-window resize panic, X11
  geometry and crash cleanup, config reload. Details in `HANDOFF.md`.

## Setup-and-use milestone (2026-12-22)

- [x] `ext-session-lock`: a crashed locker keeps the session locked (dark red
  screen, no client has input). `ctrl+alt+l`, the `lock` action or
  `sora-cli lock` restarts it; only the lock holder can unlock.
- [x] Background and blur textures are cached; blur passes run only when the
  background, output size or blur settings change.
- [x] XWayland follows the output scale on config reload and window resize.
- [x] One-step `packaging/install.sh`: binaries, login session, portal
  preferences, systemd target, default config and bar.
- [x] VT switching (`ctrl+alt+Fn`) and media/brightness/print keys.
- Verified in a headless cage with real key events, `swaylock` killed with
  SIGKILL, X11 geometry at scale 1.0 / 1.5, and the installer in a sandbox
  with an empty home directory.
- [ ] Not verified: a login through greetd/SDDM and VT switching on real
  hardware.

## Hyprland-parity binds (2026-12-22)

- [x] Directional focus/swap, keyboard resize, split toggle, pseudotiling,
  special workspace, wheel binds, repeating and lock-screen binds,
  `nested_modifier`, `drag_modifier`. Exercised with real key and wheel events
  in a headless cage; 77 tests.
- [x] Touchpad gestures (`gestures.rs`), with made-up events only.

## Built-in lock screen (2026-12-22)

- [x] `sora-lock` with `[lock]` settings; default locker, installer, PAM service.
  Checked with real key events in a headless cage and a private PAM directory.
- [ ] Not verified: the real system password, the DRM session, several outputs.

## Wallpaper picker and theme (2026-12-22)

- [x] `sora-wallpaper`, the Quickshell picker, `theme.toml` in sora and
  `sora-lock`. Checked with real key events in a headless cage.
- [ ] Not verified: the DRM session, mouse input in the picker.

## Remaining / future work

- (Nested, sora cannot apply hardware tap-to-click or per-device accel.)
- [ ] External PipeWire screen-sharing portal (deliberate backlog;
  XWayland, `wlr-screencopy`, blur and rounded corners are implemented).
- [ ] wlcs conformance gate re-run on a machine with the wlcs binary (last run:
  alpha 0.1, 121 passed + 5 expected failures).
