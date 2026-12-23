# HANDOFF — sora

Operational document for this repo: working rules, decisions, progress and
file map. The roadmap (milestones M0–M6) lives in
`/home/ona/.opencode/plan/sora-plan.md`.

## Release

- **2026-12-23 — 0.3.0** (`v0.3.0`): the shell, settings window, presets, light/dark, touch, lock screen
  and wallpaper programs. README pictures and video are still those of 0.2.0; wlcs was not run.
- **2026-12-22 — 0.2.0**: first tagged release (`v0.2.0`), notes from
  `CHANGELOG.md`. READMEs got a header, screenshots and an animation from
  `docs/assets/`; the 1080p video is a release asset, not in git. Both were
  recorded from sora in a headless cage with a throwaway `HOME`, a private
  D-Bus and stubbed `nmcli`/`wpctl`, so nothing personal is visible (the WLAN
  name and volume in the bar are placeholders).
  Corrected on the way: minimum Rust is 1.88 (let chains), Fedora package names,
  the wlcs link.
  To release: bump `version` in `Cargo.toml`, build (updates `Cargo.lock`), add
  a `CHANGELOG.md` section, update badges in the four READMEs, wait for CI, tag.
- **2026-12-20 — public repo**: created https://github.com/navik677/sorawm
  (alpha 0.1) and pushed the full history on branch `main` (local branch
  renamed master → main). Documentation pass shipped with it:
  - `README.md` — full English doc: purpose, features, status, architecture,
    build/install/run, complete configuration guide, IPC reference,
    testing, known limitations, troubleshooting. Alpha 0.1 marked
    prominently.
  - `docs/README.{uk,ja,es}.md` — full translations (UA/JA/ES) with a
    language switcher on every page.
  - `examples/quickshell-sora-demo/shell.qml` — the demo bar shell now
    ships inside the repo (copied from the live `~/.config` copy).
  - `Cargo.toml` repository URL updated to the new repo.
  - All Hyprland/hyprctl references removed from the four READMEs and the
    GitHub repo description (user instruction: nothing was taken from
    Hyprland, so the project is presented on its own terms; internal code
    comments keep the design references).

## Working rules

- **Commit after every completed step, absolutely no exceptions** (user
  instruction, 2026-12-19). A step = one validated unit of work: build +
  `cargo fmt` + `cargo clippy` green before the commit.
- Never push — **superseded 2026-12-20 by explicit user instruction**: the
  project is now published at https://github.com/navik677/sorawm (branch
  `main`); pushing finished steps there is allowed.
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
  `draw_render_elements` scale argument. Commit `95dac13`.
- M2 step 3+4 — workspaces (per-workspace dwindle layouts, switch, move
  focused window, focus restore) + compositor keybinds (Super+Q close,
  Super+1..9 switch, Shift+Super+1..9 move, Super+H/J/K/L focus cycle),
  render/damage/frame throttling filtered by active workspace. Keybinds not
  yet exercised by hand (no wayland key injection tool on this machine);
  logic covered by build + layout unit tests.
- M2 step 5 — floating toggle (Super+V): focused window leaves the dwindle
  tree, gets a centered 800x600 rect + configure; toggling back re-inserts
  and re-tiles. Focus moved to `Sora.focused` (single source of truth) with
  per-workspace focus memory, so floating windows stay keyboard-reachable.
- M3 step 1 — config (TOML via toml_edit): `~/.config/sora/config.toml`
  with `[general] workspaces` and `[[bind]]` table (keys/key/action/arg);
  defaults mirror the classic Hyprland-like keymap; unknown keys/actions
  dropped with a warning; hot-reload by polling file mtime each frame;
  2 unit tests. NOTE: fixed KEY_V — linux keycode 47, the old constant 25
  was KEY_P. Start-up config file created with a commented sample.
- ROOT CAUSE of the "partial rendering" artifact found and fixed: the loop
  cleared the ENTIRE frame every frame but passed the (partial) frame damage
  to `draw_render_elements`, which clips element drawing to it. Any window
  not dirty in the current frame was therefore erased to the clear color —
  foot (continuous partial damage) showed only its last damage region, and
  with two clients only the last-dirty one survived. Fix: clear full frame,
  draw ALL elements over the full frame. Verified: two test clients both
  render; foot with output renders fully on opaque background.

- M4 step 1 — animation engine (`anim.rs`, damped spring + 2 tests):
  window map fade-in (alpha 0->1), spring stepped per frame with clamped
  dt, animating windows keep frames dirty, alpha passed to render
  elements. Verified: alpha ~0.87 at 0.25 s vs 1.0 settled.
- M4 step 2 — borders: 2px*scale solid bars per window, accent blue for
  focused, neutral gray otherwise. Verified on screen (two clients).
- M4 step 3 — render loop restructured per window in z-order with
  shadow -> content -> border interleaving (fixes a borrow conflict:
  elements are collected before `renderer.render`); floating windows get
  a two-layer offset drop shadow (verified: 15,15,18 over 25,25,31);
  close requests fade the window out (alpha spring to 0) while the
  toplevel dies naturally.
- M4 deferred (documented, not dropped): rounded corners (needs a custom
  shader/element), move/workspace-switch animations, real blurred shadows.
  "Hyprland feel" acceptance is partial: open/close/border/shadow/fade.
- M3 step 2 — IPC: unix socket `$XDG_RUNTIME_DIR/sora.sock` (non-blocking,
  polled per frame; a blocking listener froze the loop once), line protocol,
  commands: close, workspace N, movetoworkspace N, focus next|prev,
  togglefloating, exit, activewindow, workspaces, version. `crates/sora-cli`
  sends them. Verified end-to-end with test-client. NOTE: activewindow
  reports id+rect, not title — smithay 0.7 keeps titles in private role
  data; track SetTitle ourselves if needed (M5).
- Architecture (user directive): sora is the compositor CORE only — no UI
  code in the repo. Bars/shells are separate modular components outside the
  repo (waybar-like bar, Quickshell shell), coupled to sora solely through
  the IPC socket. Demo shell lives at `~/.config/quickshell/sora-demo/`
  (external Quickshell config; discovers workspace count via
  `sora-cli workspaces`, switches via `sora-cli workspace N`, path
  overridable with `SORA_CLI` env).
- Idle CPU fix: winit `dispatch_new_events` pumps with a zero timeout, so
  the loop spun at ~98% CPU when idle; added a 2 ms sleep on the no-damage
  path. Verified: 97.6% -> sleeping (`Sl`), exits on TERM.
- M5 step 1 — wlr-layer-shell (commit `8dd0fc2`): WlrLayerShellState +
  handler; layer surfaces map onto the nested output via smithay LayerMap;
  initial configure on first commit, arrange() per commit; Background/
  Bottom layers render below windows, Top/Overlay above; tiling area =
  non-exclusive zone (bars reserve space); pointer_focus checks layer
  surfaces first (click-to-focus stays window-only). Verified on screen:
  Quickshell demo bar renders at top with exclusive zone (pixel check:
  bar #1e1e2e rows 0..53 phys, window border starts at 54).
- Pointer input findings (open): under Hyprland 0.57 the nested sora window
  receives wl_pointer motion only while it is FOCUSED in Hyprland
  (`hl.dsp.focus({window='<address>'})` then hover -> motion flows, probe
  scripts in /tmp/opencode/pointer-probe*.sh); unfocused hover and button
  injection remain unverified — no click injection tool on this machine.
  Layer-surface pointer routing is implemented but not end-to-end verified.
- M5 step 2 — foreign-toplevel-management (commit `7c3eb8b`): every mapped
  toplevel gets a ForeignToplevelHandle; title/app_id read from the public
  XdgToplevelSurfaceData role data and kept fresh via title_changed /
  app_id_changed (send_title + send_done), handles closed on window death.
  IPC `activewindow` now reports the real title (M3 limitation resolved).
- Output scale fix (commit `d05f3cf`): the Resized handler reset scale to
  None, so layer geometry and the tiling zone treated physical as logical
  (clients configured ~1.5x too large). Now keeps Fractional(scale).
- Layer zone re-layout (commit `4b76e76`): new_layer_surface /
  layer_destroyed now set layout_dirty, so mapping a bar after windows
  re-applies the non-exclusive zone. Verified: zone shrinks to y=36 h=1120
  when the demo bar maps, foot text renders below the bar, focus border ok.
- Misdiagnosis resolved: "black foot" was a crop offset artifact — the foot
  prompt/text sits at the very top of the window and the crop started below
  it; the terminal background is genuinely near-black so empty areas look
  like "not rendered". Foot renders correctly with and without the bar.
- Deadlock note: `Window::with_surfaces` hands the closure already-locked
  surface states (traversal holds the lock); nesting `with_states` inside it
  deadlocks. The exploratory SORA_TREE_DEBUG block was removed for this.

- M5 step 3 — output-management verified: `wayland-info` against sora-0
  shows wl_output v4 + zxdg_output_manager_v1 v3 (plus layer_shell and
  ext_foreign_toplevel_list).
- M5 session-lock (commit `8316297`): ext-session-lock-v1 server via
  smithay SessionLockManagerState; lock grabs keyboard focus for the lock
  screen and renders it as a full-output overlay above layer surfaces;
  pointer_focus routes to the lock screen while locked; keybinds inert;
  dead lock surfaces auto-unlock (superseded, see "Setup and use"). Verified E2E with `sora-client --lock`
  (protocol-compliant test client): lock screen covers the output,
  unlock restores the desktop.
  - smithay gotcha: `LockSurface::send_configure` is a no-op until the
    server sets a pending size (`server_pending`); set the size in
    `new_surface` before smithay's bind-time configure goes out, or the
    client never sees a configure and any commit is a protocol error.
  - wayland-client gotcha: requests queued inside event handlers are not
    sent until the next flush/roundtrip — flush explicitly before sleeping.
  - Quickshell 0.3.1 lock client is NOT protocol compliant: it commits the
    lock surface before acking the first configure (smithay kills the
    client), and `WlSessionLock.unlock()` is missing at runtime although
    the qmltypes lists it (unlock via `locked = false`). The demo config
    `~/.config/quickshell/sora-lock/` stays for reference but cannot work
    against smithay's strict hook; `sora-client --lock` is the verifier.

- M5 demo-shell acceptance (2026-12-19): the external demo bar
  (`~/.config/quickshell/sora-demo/`) is verified live under sora:
  workspaces poll over IPC (`sora-cli workspaces`, 1 Hz), active one
  highlighted, taskbar entries from foreign toplevels with the focused
  window highlighted, clock ticks. Screenshot-verified; poll counters and
  clock advance between captures, so the bar repaints live.
  - Commit `1ac6dc8` — zwlr-foreign-toplevel-management server: Quickshell
    0.3.1's `ToplevelManager` is a **zwlr** client (Hyprland advertises
    both variants, which is why the bar worked there but not here), so
    sora now serves the wlroots protocol next to smithay's ext one:
    manager v3, per-window handles, title/app_id/activated mirroring,
    closed events, initial burst + replay to late-binding managers,
    activate/close forwarded to the compositor.
    - wayland-rs gotcha: protocol `array` events marshal as raw bytes with
      a byte-count header; the zwlr `state` event needs each enum value
      as little-endian u32 bytes (Qt divides the byte size by 4).
  - Commit `b94d1bc` — fix: frame callbacks now drained for layer and lock
    surfaces. Qt-style clients pace rendering with `wl_surface.frame`;
    without them a bar commits exactly one buffer and stalls forever
    (this is why bars/clocks looked "frozen" in earlier probes).
  - Quickshell 0.3.1 `Process` signals are `started`/`exited`: assigning
    `onFinished`/`onErrorOccurred` fails config load ("non-existent
    property") because those are C++ virtuals, not QML signals.
  - Hyprland 0.57 focus dispatch needs the selector prefix:
    `hyprctl dispatch 'hl.dsp.focus({window="address:0x..."})'`; a bare
    address string is silently ignored (dispatch says ok, focus stays).
  - Test hygiene: killed probe scripts can leak sora/foot/quickshell
    processes; leaked instances poison screenshots (stale bars, wrong
    sockets). `pkill -x quickshell; pkill -x foot; pkill -f 'debug/sora$'`
    before every E2E run (never `pkill -f` a pattern matching the shell
    command itself — it kills the running shell).

- M6 progress (2026-12-19):
  - Commit `e45bb30` — idle-inhibit: `zwp_idle_inhibit_manager_v1` global,
    inhibitor surfaces tracked in `idle_inhibitors` (dead ones pruned each
    loop) for future power management; `sora-client --inhibit` probe
    verifies add/remove end to end.
  - Commits `cec6368`/`355f853` — README rewritten for the M0–M5 state
    (architecture, protocols, IPC, config) plus packaging basics
    (`packaging/sora.desktop`, `cargo install` instructions verified with
    a release install into a test root).
  - Commit `f2af7c8` — `sora-wlcs` cdylib: the wlcs runner dlopens it and
    drives sora **out-of-process** (unlike smithay's in-process wlcs_anvil):
    `start` spawns the compositor with a private `XDG_RUNTIME_DIR` (the
    parent-session socket is symlinked in, because sora's winit backend
    reaches the parent through the same variable), `create_client_socket`
    hands wlcs a fresh connected stream, `stop` kills the child.
    Pointer/touch handles are no-ops and `position_window_absolute` does
    nothing (sora tiles), so input- and placement-dependent tests fail by
    design; the descriptor advertises exactly the globals sora serves,
    which makes wlcs skip unsupported protocol groups.
    - wlcs (canonical/wlcs main) requires such an integration module;
      older standalone runs against `WAYLAND_DISPLAY` no longer exist.
      Building it needed: googletest built+installed locally (no system
      gtest), Boost headers from the boostorg 1.93 release tarball (only
      header-only parts are used), and two local build fixes in the wlcs
      tree: `-DHAVE_INSTANTIATE_TEST_SUITE_P=ON` (its check runs before
      find_package(GtestGmock) and false-positives) and
      `-Wno-error=subobject-linkage` for newer GCC.
  - Commit `a1c5ae0` — fix: dead windows are pruned between
    `dispatch_clients` and `flush_clients`. Foreign-toplevel handles learn
    about a destroyed window only in `prune_dead`; when that ran at the top
    of the event loop, a client that destroyed a window and immediately
    roundtripped (`wl_display.sync` barrier) could see the sync callback
    before `closed` was ever queued. Found by wlcs
    `ExtForeignToplevelListTest.detects_toplevel_closed`.
  - Conformance harness `crates/sora-wlcs/conformance/`: `run.sh` runs wlcs
    against the module and diffs failures against
    `expected-failures.txt` (prism-style gate: regressions and stale
    allowlist entries both fail). Full-suite baseline (978 tests): 282 pass,
    696 fail, 385 skipped; `test-filter.txt` is a negative filter excluding
    the known-failing families (input injection, absolute positioning,
    smithay 0.7.1 validation gaps, virtual-pointer) with a comment per
    category; individual pointer-driven tests inside otherwise-green
    families are allowlisted instead. The gate runs 126 tests
    (123 passing + 3 allowlisted pointer-driven ones) and is green
    (2026-12-20, after window states landed). Smithay's own CI only runs a
    curated wlcs subset against anvil, so a green full suite on a smithay
    base is not expected.
    - Real gaps the suite surfaced for later: xdg configure ack
      validation order differs from the protocol tests (smithay 0.7.1);
      zwlr state mirroring and window-state requests were implemented
      right after (below).
  - Commits `478b46a`/`8b81e26` (2026-12-20) — window states: client
    xdg_toplevel requests (set/unset maximized/fullscreen, minimize) are
    applied through `Sora::set_window_states`: flags live on
    `WindowEntry`, pending xdg state bits are set before every configure,
    maximized/fullscreen windows take the whole tiling zone in
    `apply_layout`, minimized windows are skipped in rendering, input and
    focus cycling. zwlr-foreign-toplevel handles mirror the flags into
    their `state` event and forward taskbar set/unset requests
    (maximize/fullscreen on a minimized window restores it — wlroots
    semantics); focus changes now send an xdg configure when the
    Activated bit flips (`Window::set_activated` only touches the pending
    state). `ForeignToplevelHandleTest` and
    `XdgToplevelStableConfigurationTest` are re-included in the gate; the
    3 remaining pointer-dependent failures are allowlisted in
    `expected-failures.txt` (they run and fail on purpose, so a fix or a
    new regression is detected).
  - Commit `12887ef` (2026-12-20) — headless gate: the suite spawns one
    sora per test, which used to pop ~126 winit windows onto the user's
    session. `run.sh` now boots a headless `cage` (wlroots) instance in a
    private runtime dir and points `WAYLAND_DISPLAY`/`XDG_RUNTIME_DIR` at
    it — the integration module symlinks the parent socket from those
    variables, so every spawned sora renders into cage. Verified: sora +
    a wlcs subset run fine under zero-output cage-headless (software
    EGL). `SORA_WLCS_HEADLESS=0` opts back into the current session;
    cage and its dir are cleaned up by the trap.

  - Commit `d384169` (2026-12-20) — daily-driver polish, part 1: window-state
    keybinds (`472b9da`: super+f fullscreen, super+m minimize/restore,
    super+shift+m maximize; configurable actions) and inter-window gaps
    (`d384169`: `[general] gap = N`, each tile inset N/2 per side, applied
    hot on config reload, unit-tested in the pure layout engine). Gaps
    verified visually under nested sora: gap=0 vs gap=24 screenshots show
    the inset changing live through hot-reload without a restart.
  - Commits `7ef72ef`/`2722218` (2026-12-20) — daily-driver polish, part 2:
    window-swap keybinds (`super shift h/j/k/l`, tree order, wrapping;
    `Layout::swap` finally wired) and floating-window pointer drag/resize
    (`super`+left move, `super`+right resize from the edge under the
    pointer, 50×50 minimum, configures during resize; grabs are
    compositor-only so clients see no phantom input; inert under session
    lock). Drag/resize has no injection tool on this machine — code-reviewed
    and built, manual click test still open (same bucket as the existing
    pointer-verification note below).
  - Commit `ca94703` (2026-12-20) — daily-driver polish, part 3:
    workspace-switch slide animation. `Sora::ws_slide` spring gets a ±64
    logical-px kick on `switch_workspace` (direction of travel) and the
    render path offsets the active workspace's window map by it (damage
    loop, element render and border/shadow loop all use the same offset);
    the spring steps in the animation loop and keeps full damage until it
    settles. Render-only: client geometry and buffers are untouched.
    Verified visually: first grim right after `sora-cli workspace 0`
    shows the window mid-slide (offset with clear-colour gap on one
    side), later shots settled. The conformance gate was re-run after
    these render/input changes and stayed green (123 + 3 allowlisted).

- Daily-driver polish, part 4 (2026-12-20, manual session with the user):
  - `438b20b` — default modifier Alt instead of Super (nested sessions keep
    Super for the parent; Super stays parseable via `[[bind]]`).
  - `a2a92bc` — Hyprland-style spiral dwindle: new windows split the focused
    one with an aspect-aware direction (wide -> side-by-side, tall ->
    stacked) instead of the old always-horizontal banding.
  - `1d2e892` — **keybinds never matched**: smithay delivers xkb keycodes
    (evdev + 8) while the config keymap and modifier constants are evdev;
    alt arrived as 64 but the handler watched 56, so held_mods stayed 0
    forever. Convert at the input boundary. Diagnosed from debug logs
    (q=24, enter=36, alt=64, super=133).
  - `58c8bee` — re-tile when layer surfaces move the usable zone: a bar
    restyle commits on its layer surface without any toplevel commit, so
    tiles/borders kept stale geometry under the bar.
  - `969fc3a` — evict 1×1 helper toplevels (wl-clipboard & friends) from
    tiling/render/focus after a 1s grace period; they used to steal dwindle
    slots and starve real windows (foot-with-micro ended up quarter-sized).
    Evicted helpers are closed in zwlr taskbars and focus moves off them.
  - `9843243` — Hyprland-style workspace-switch carousel: outgoing
    workspace slides out, incoming slides in, both rendered while the
    transition spring runs (was a 64px nudge of the incoming map only).
  - User-reported "sora window froze" (twice) was NOT a freeze: the process
    exited cleanly at 01:23:48 with no panic and no core dump (most likely
    alt+shift+q during bind testing). The dev stand now runs sora under a
    wrapper that appends `SORA EXIT=<code>` to the log, so future deaths are
    distinguishable. coredumpctl shows the user's andub player SIGSEGV'd
    separately — unrelated to sora.

- Daily-driver polish, part 5 (2026-12-20, kitty session):
  - `3aa1941` — helper eviction never touches 0×0 windows (no buffer
    committed yet); slow-starting clients were being yanked at 1s.
  - `0d38639` — `spawn` action + `command` config field; default bind
    `alt+enter` spawns kitty pointed at sora's socket.
  - `df001b4` — **kitty didn't tile**: the map-time configure carried
    size 0×0 and kitty answered with `xdg_toplevel.set_maximized`
    (protocol-legal, honored), opening maximized over the whole zone.
    No map-time configure anymore; the first layout pass configures
    with real geometry. Verified with a WAYLAND_DEBUG trace (request
    gone) and tile geometry (kitty takes its half under the bar).
  - Conformance gate re-run after the configure-on-map change: result
    recorded below when it lands.

- Daily-driver polish, part 6 (2026-12-20, kitty root cause + gate):
  - kitty's escape from tiling had two layers:
    1. sora's map-time configure (0×0, later even sized) made kitty
       answer with `xdg_toplevel.set_maximized`. Fixed by never
       configuring on map (`df001b4`); the first configure goes out
       with real tile geometry from the layout pass.
    2. kitty itself caches window state: `~/.cache/kitty/main.json`
       had `"window-state": "maximized"` written by the buggy session
       and kitty restores it on every start. Moved aside to
       `main.json.bak-sora` (not deleted).
  - `012bfd8` — removed the "ignore startup maximize until a sized
     configure" guard: it broke three foreign-toplevel conformance
     tests (wlcs maximizes before the first sized configure) and never
     fired for kitty anyway. Also dropped the dead
     `sent_sized_configure` field.
  - Conformance allowlist grew by `XdgToplevelStableConfigurationTest
     .defaults` and `XdgToplevelStableTest.wm_capabilities_are_sent`
     (both assert the 0×0-on-map placeholder sora deliberately does
     not send; rationale in the file).
  - Gate after all of the above: 121 passed + 5 expected failures,
     exit 0 (`/tmp/opencode/runsh9.log`). Unit tests 18/18, clippy 0.
  - Virtual-screen session (nested stand): verified tiling (foot +
     kitty stacked under the bar), workspace carousel mid-switch,
     workspace switching and movetoworkspace, empty-workspace paint,
     bar clock; screenshots in /tmp/opencode/{stand,ws3,ws2empty,
     final-1}.png. A "wallpaper showing through empty workspace"
     sighting did not reproduce on a clean stand — parent-session
     compositing artifact during rapid screenshot cycling, not sora.

- Code audit bug fixes (2026-12-22, full tracker in `STATUS.md`):
  - `3569af3` layout tiny-area clamp panic guard + drop subtree clones +
    unit test; `1536de8` demo bar sends 0-based workspace index;
    `7f17fe0` stable focus cycle (layout order + floating by id, no z-order
    mutation), skip minimized/utility on workspace restore, verbose
    `focus_window` rebuild removed; `dbe76e6` maximized uses the tiling
    zone rect (bar offset honored), fullscreen the full output rect,
    floating centering honors `area.loc`; `5a7c2eb` `movetoworkspace`
    preserves floating, advances/clears focus with deactivation and keeps
    `workspace_focus` in sync; `ce90325` evicted utilities drop their ext
    foreign handle; `2996385` unknown modifier typo drops the whole bind
    (with test); `c85b218` keyboard modifiers derived from xkb
    (`input_intercept`) + reset on focus loss + consumed releases swallowed,
    non-blocking buffered IPC, hot-reload workspace count grow/shrink,
    lock unlock restores focus / resets `lock_surfaces_seen` / resizes lock
    surfaces, full-frame submit damage; `fe0e0a5` typed `WindowStates`
    struct, deduped surface lookup, `serial::wrapping_add`,
    `SORA_RENDER_DEBUG` hoisted, `zwlr_toplevel` unit tests (22 total).

- Compositor follow-up (2026-12-22) — fixes and shell-facing features:
  - `d3030b4` pointer focus now returns coordinates local to the hit
    surface (popups/subsurfaces were receiving window-local coordinates);
    layer hit-testing follows Overlay > Top > Bottom > Background and
    reverse map order inside each layer.
  - `56b1ae1` layer-shell keyboard interactivity: Exclusive layers grab
    keyboard focus on commit, OnDemand/Exclusive layers take focus on
    click (`focus_layer_at`), layer destruction restores window focus,
    and clicks on layer surfaces no longer focus/drag a window underneath.
  - `0b4227d` IPC `subscribe` command: long-lived event stream (initial
    `workspace active=N count=M` + `activewindow <info>`, then a line on
    each change) so shells can drop polling.
  - `afa59ea` popup grabs/reposition: `xdg_popup.grab` chains are tracked
    and dismissed by outside clicks (swallowed) or Escape; parent-popup
    clicks dismiss only the child chain; `reposition_request` updates the
    popup state/geometry and sends `repositioned`; `PopupManager::cleanup`
    runs each loop. Full smithay seat-grab forwarding is still simplified.
  - READMEs (EN/UK/JA/ES) updated: removed resolved caveats (demo bar
    off-by-one, maximized overlap, layer keyboard, no event stream) and
    documented `subscribe` plus the new popup behaviour.

- Daily-driver milestone (2026-12-22, details in `STATUS.md`):
  - `8c642eb` calloop event loop: winit `EventSource`, Wayland listener +
    display poll fd (dup `OwnedFd`), IPC listener + per-connection calloop
    sources, `notify` config watcher via channel (mtime fallback), 1 Hz
    housekeeping timer, 16 ms dispatch timeout only while animating; no
    idle busy-loop. Split `app.rs`/`input.rs`/`render.rs` out of main.
  - `b4dc7c8` full xdg_popup seat grabs (smithay `PopupGrab` +
    `PopupKeyboardGrab` + `PopupPointerGrab`), Escape release, outside
    click dismissal, nested grabs, `reposition_request` (already).
  - `7bcfc03` config expansion: `config.example.toml`; `[autostart]
    exec-once`; `[[monitor]]` (size/refresh/scale/x/y); XKB
    layout/variant/options/repeat (`XkbConfig`, hot-swapped); touchpad/mouse
    natural_scroll/tap_to_click/accel; `[decoration]` colors/border_width;
    `[[window_rule]]` app_id/title/floating/workspace/opacity/size.
  - `dabd51b` event-driven Quickshell demo bar: `sora-cli subscribe` +
    SplitParser, workspace pills, active title, taskbar (activate/close),
    battery, clock.
  - `1906345` headless real-protocol test harness (`test_support.rs`:
    wayland-client over UnixStream pair -> Display<Sora>) and 31 unit tests:
    state (focus cycle, workspace move/floating, window rules, layer
    exclusive zones + max/fullscreen geometry) and ipc (commands, subscribe
    lines/broadcast).
  - Window rules now apply on first commit (after client sends app_id/title),
    not at role creation; covered by test.
  - READMEs EN/UK/JA/ES and STATUS updated.

- Tiling bugfix pass (2026-12-22, details in `STATUS.md`): focus recovery
  after close/unmap, minimize frees tile + advances focus + restore
  re-inserts, floating maximize/fullscreen with rect restore, togglefloating
  uses the real tiling zone, workspace switch fallback focus, taskbar
  activate switches workspace/restores minimized, utility eviction focus
  cleanup, tiny-area gap clamp; +6 regression tests (37 total).

- Kitty overlap fix (2026-12-22): kitty's cache `~/.cache/kitty/main.json`
  had `"window-state": "maximized"` again, so every new kitty sent
  `xdg_toplevel.set_maximized`; sora made tiled maximized windows cover the
  whole tiling zone, so all kitty windows overlapped. Tiled maximize is now
  state-only (protocol/taskbar flags still tracked) while floating maximize
  still fills the zone; no 0×0 configure from `set_window_states` before
  first layout; hidden-workspace moves configure target tile size.
  Regression test added.

- Native session backend (2026-12-22): `54dbdc7` adds `drm.rs` with
  libseat/logind session, DRM/KMS output via DrmOutputManager + GbmGlesBackend
  (GpuManager), libinput input, VBlank frame recycling, session pause/resume,
  and `sora --drm` / `SORA_BACKEND=drm` selection; `RenderBackend` enum in
  `app.rs` routes rendering to winit or DRM. Packaging: `sora-session.sh` and
  `sora-session.desktop`. Nested winit path verified via headless cage
  screenshot after the render/input refactor. Real-hardware DRM test pending
  (must be started from active TTY or display manager; do not launch from the
  nested session as it would compete for DRM master).

- Firefox black-screen fix (2026-12-22): `build_scene` built a mixed list
  and reversed the whole scene at the end. Smithay's
  `AsRenderElements::render_elements` already returns a surface tree
  front-to-back, so reversing flipped each window's internal order: the
  toplevel surface was treated as in front of its subsurfaces. Firefox
  renders its UI into a desync subsurface (#19) and sets an opaque region on
  the transparent toplevel parent, so `draw_render_elements` hid the
  subsurface behind the parent's opaque claim and the window showed only the
  clear color. `build_scene` now emits elements front-to-back directly
  (cursor, lock, overlay/top layers, windows with border -> tree -> shadow,
  bottom/background layers) without a final reverse. Verified with a nested
  headless-cage screenshot: Firefox renders its full white UI inside sora
  (foot still renders correctly). Also validate linux-dmabuf imports against
  the renderer's supported `FormatSet` and log/reject unsupported formats
  instead of blindly accepting them.

- Pointer input fix (2026-12-22): `Sora::pointer_focus` returned
  surface-local coordinates as the focus origin and `pointer_motion` passed
  them both as `MotionEvent.location` and as the focus origin. Smithay's
  `PointerHandle::motion` expects the pointer position in global compositor
  space plus the surface origin in global space, and subtracts the origin for
  surface-local events; both were surface-local, so clients always received
  `(0, 0)` for enter/motion. Clicks/scroll hit the top-left corner of
  Firefox instead of the cursor (and touchpad taps were disabled because
  libinput device config was never applied). `pointer_focus` /
  `layer_surface_at` now return the surface origin in compositor space,
  `pointer_motion` passes the global position, and `pointer.frame` is sent
  after motion and button events. Libinput `DeviceAdded` now applies
  `[input.touchpad]` `tap_to_click` (tap + tap-and-drag), `natural_scroll`,
  two-finger scroll method, and per-device `accel` (touchpad vs mouse) is
  used for relative motion. Regression test
  `pointer_focus_and_client_events_use_local_surface_coordinates` drives a
  real wl_shm toplevel + wl_pointer client and checks local enter/motion,
  button/axis delivery and frame events (38 tests).

- Workarea auto-scale (2026-12-22): centralized workarea sync in
  `Sora::update_workarea()` (called from `App::tick`): arranges layer
  surfaces every tick, detects any change of the non-exclusive zone and
  re-applies the layout automatically, so bars/docks (waybar, Quickshell)
  mapping, restyling, unmapping or changing exclusive zone scale the tiled
  area dynamically. Floating windows now auto-fit the workarea in
  `apply_layout` (aspect-preserving scale-down when larger than the zone
  plus position clamp, on every workspace, including restored
  maximize/fullscreen rects); floating drag/resize is clamped to the
  workarea so windows cannot be lost behind bars or off-screen. Verified
  with nested headless-cage screenshots using real waybar and Quickshell
  demo bar (foot shrinks below the bar and expands back when waybar exits);
  +2 tests (40 total): `workarea_change_auto_scales_tiled_and_floating_windows`
  and `floating_drag_is_clamped_to_workarea` (test harness now can destroy
  layer surfaces).

- Daily-driver protocol pack (2026-12-22):
  - `wlr-screencopy-v1` (version 2, shm) in `screencopy.rs`: queued capture
    frames are serviced on the next render by drawing the scene into a GLES
    `GlesRenderbuffer` offscreen (works for both winit `GlesRenderer` and
    DRM `MultiRenderer`), reading back via `ExportMem` with row flip, and
    copying into the client's shm buffer (ARGB8888/XRGB8888), supporting
    full-output and region capture, `copy_with_damage` damage event, flags
    and timestamps. Verified with `grim` inside nested sora: full capture
    and `-g` region capture match the outer compositor screenshot.
  - Clipboard/selection: `zwp_primary_selection_device_manager_v1`,
    `zwlr_data_control_manager_v1` + `ext_data_control_manager_v1`
    (clipboard managers). Selection focus is now actually synchronized with
    keyboard focus (`set_data_device_focus` / `set_primary_focus` in
    `SeatHandler::focus_changed` and `clear_focus`), fixing cross-client
    copy/paste.
  - `xdg_activation_v1`: external tokens activate/raise the requested
    window (switches workspace, unminimizes, focuses); token timestamps
    validated and tokens consumed.
  - `wp_fractional_scale_v1` + `wp_viewporter`: preferred scale is sent on
    `get_fractional_scale` and refreshed on every commit from the output
    scale.
  - `ext_idle_notify_v1` (v2, independent implementation in
    `idle_notify.rs` because smithay's helper requires a `LoopHandle<Sora>`):
    `idled`/`resumed` driven by real input activity from `Sora::mark_activity`
    (`pointer_motion`, `pointer_button`, `pointer_axis`, `keyboard_input`),
    honoring idle inhibitors for normal notifications and ignoring them for
    input notifications; ticked from `App::tick`.
  - `wp_cursor_shape_v1` for named cursor requests from clients.

- XWayland support (2026-12-22): smithay `xwayland` feature enabled; new
  `xwayland.rs` spawns `Xwayland` at startup (picks a free display, exports
  `DISPLAY=:N` to autostart/keybind-spawned commands) and starts `X11Wm`
  on the calloop `App` loop (XwmHandler/XWaylandShellHandler implemented
  for both `Sora` and forwarding `App`, since XWayland avoids the nested
  window model). X11 windows are mapped into the normal `WindowEntry` list,
  tiled or floating (dialogs/menus/tooltips), get foreign/zwlr taskbar
  handles, apply window rules, are configured via `X11Surface::configure`
  and support maximize/fullscreen/minimize/close. Override-redirect
  windows are tracked separately (`override_redirect` flag), kept out of
  tiling/focus cycles and positioned by the X client. Keyboard focus uses
  a new `FocusTarget` enum (Wayland surface or X11 surface) and
  `PointerTargetFocus` to satisfy popup-grab bounds; `X11Surface`'s
  `KeyboardTarget` sets X11 input focus, and X11 windows re-focus when
  their wl_surface gets associated. Wayland↔X11 clipboard and primary
  selection are bridged (`SelectionHandler::new_selection/send_selection`
  and `XwmHandler::new_selection/send_selection/cleared_selection`).
  Verified in nested sora under headless cage: `xdpyinfo -display :N`
  succeeds and `xmessage` maps as a tiled window with full rendering
  (screenshot check).

## Next

- Multi-monitor and hotplug on the DRM backend; multi-GPU.
- Re-run the wlcs gate (needs the external binary); last run was alpha 0.1.
- Per-element rounded clipping, so floating corners show the window below.
- Touchpad workspace gestures, a built-in screen-sharing portal.
- Test on hardware other than the owner's laptop; greetd/SDDM login.

## Resolved: "client surfaces render partially" was a misdiagnosis

Conclusion (2026-12-19, final): the texture path was never broken. The real
bug was frame-damage handling: full-frame clear + damage-clipped element
drawing erased every window that was not dirty in the current frame (see
Done section). With that fixed, empty foot shows "first row + black"
(correct for an empty terminal), foot with output renders fully, and several
earlier screenshots were also cropped at stale window positions. Colour
calibration: wl_shm argb8888 is B,G,R,A in memory; yellow bytes render cyan.
Original symptom text kept below for history.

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

RESOLVED (2026-12-19): the "partial texture" artifact was a misdiagnosis.
Final probes with the extended test-client and foot:

- P6 opaque resize 400x300 after rotations: renders FULLY.
- P7 same-size buffer with partial damage (foot-like pattern): renders FULLY.
- P8 foot with output (`foot -e bash -c 'seq 1 40'`): renders FULLY; an empty
  foot shows exactly "prompt line + black", which is what the old screenshots
  showed — correct rendering of an empty terminal, not a bug. Some earlier
  crops were also misaligned (Hyprland moves the sora window between runs;
  always re-query `hyprctl clients -j` for the Smithay window position).
- The semi-transparent look in screenshots is the user's Hyprland applying
  opacity/blur to the Smithay window, not a sora bug.

Known smithay 0.7.1 limitation: `on_commit_buffer_handler` skips
`is_sync_subsurface` surfaces, and sync is the DEFAULT (`SubsurfaceState.sync
= true`), so sync subsurfaces never get a `RendererSurfaceState` and are not
rendered by `draw_render_elements`. foot's CSD corners still appeared, but if
a client relies on sync subsurfaces they will be invisible. Revisit in M6 if
needed (set_async on our side is impossible; would need a custom buffer path).

Unexplained minor: probe9 (transparent 400x300 resize after rotations) showed
stale red at the new size. Not blocking (terminals use opaque buffers); keep
in mind if alpha-buffer issues appear.

Debug switches kept in code: `SORA_TREE_DEBUG` (surface-tree log),
`SORA_RENDER_DEBUG` (per-frame window geometry + RendererSurfaceState buffer
id/size/view via `with_renderer_surface_state`).

## Daily-driver polish (2026-12-22)

- `d6c1434` **appearance config**: `[appearance]` section parsed into
  `AppearanceConfig` (border width/radius/colors, opacity, blur
  enabled/radius/passes, gaps_in/gaps_out) with legacy `[decoration]` and
  `[general] gap` mapped for compatibility; `Config::gaps()`;
  `Layout::set_gaps` inner/outer gaps; hot-reload in `app.rs`.
- `46ebc4e` **GLES eye candy**: `render.rs` now builds a `Scene`
  (background layers, window groups, overlay) and a `PreparedScene` whose
  background is rendered into an offscreen `GlesTexture` and blurred with
  Dual Kawase shader passes (`blur_enabled`, `blur_radius`, `blur_passes`).
  Rounded corners use a `GlesTexProgram` SDF mask restoring background
  sample corners; borders and floating shadows use `GlesPixelProgram`;
  global appearance opacity scales window alpha. Shader programs cached in
  `Sora.render_resources`; if compilation fails it logs and skips the
  frame (no crash). Winit, DRM (`SceneElement` custom element) and
  screencopy all use `draw_prepared`. Verified with headless cage + gradient
  wallpaper + translucent foot (screenshot reviewed).
- `2709910` **layouts + tags IPC**: `LayoutMode::{Spiral, Master, Grid}` in
  `layout.rs` with pure assign helpers (`assign_master` 60/40 split,
  `assign_grid` ceil(sqrt) columns) and unit tests. Config `[general]
  layout` default, `Action::LayoutNext` (default alt+r). State helpers
  `active_layout`, `set_layout_mode`, `cycle_layout`, `occupied_tags`.
  IPC: `tags` (`tags active=N occupied=a,b layout=L count=M`),
  `layout [spiral|master|grid|next]` returns `layout <name>`, `tag` and
  `movetotag` aliases; subscriber broadcasts the tags line as well.
- **Warm theme + bar + docs**: `examples/quickshell-sora-demo/shell.qml`
  is now a Gruvbox/amber bottom bar (tags left with active/occupied state
  from the `tags` line, centered `dd Mon   HH:mm`, right stats CPU/MEM/BRI/
  VOL/WLAN polled every 2 s); `examples/config.gruvbox.toml` matches it;
  `config.example.toml` documents `[appearance]` and layouts; all four
  READMEs updated.
- **Compatibility regression (headless cage, software renderer)**:
  screenshots reviewed for the warm Quickshell bar (tags with active and
  occupied states, centered date/time, CPU/MEM/BRI/VOL/WLAN), foot
  (rounded corners + amber border + Dual Kawase blur over the wallpaper),
  Firefox (dmabuf buffers import and render the full UI), and mpv
  (`wlshm` window plus `--vo=tct` TUI playback in foot). Temp sora logs had
  zero WARN/ERROR lines; `~/.local/state/sora/session.log` has zero
  WARN/ERROR lines. DRM `SceneElement` path compiles but still needs a
  real-hardware session check.

## Render/window bugfix pass (2026-12-22)

- Added `XdgDecorationState` / `XdgDecorationHandler` on `Sora`; every
  decoration request is answered with `Mode::ServerSide` (configure is
  deferred to the real layout configure when no tile size exists yet, so no
  0x0 configure is sent).
- `apply_layout` now advertises `xdg_toplevel::State::Tiled{Left,Right,Top,Bottom}`
  for tiled windows and clears them for floating/fullscreen, so clients like
  foot stop rounding to cell multiples and fill the tile.
- `build_scene` computes window placement from the xdg window geometry:
  surface tree origin = `tile_loc - geometry.loc`, frame rect =
  `tile_loc + geometry.size` (fixes bottom strip / misaligned CSD content).
- `render.rs`: offscreen background and Kawase passes render with
  `Transform::Normal` (fixes vertical inversion and shifted sampling).
  Sharp background is composited full-screen; the blurred copy is drawn
  only inside each window rect via `BACKDROP_MASK` (rounded) and the
  sharp background restores the corner cut-outs (`CORNER_MASK`). Border
  shader uses portable ascending-edge smoothstep.
- Fallbacks: `RenderResources { programs: Option<ProgramSet> }` caches
  shader compilation failures; `prepare_scene` returns a scene with no
  background/blur instead of `None`; blur errors log once and keep the
  sharp background; `SceneElement::draw` and winit/screencopy catch
  `draw_prepared` errors and use `draw_plain` (clear + layers + windows +
  overlay, no effects). DRM commits always produce a frame.
- Verified in headless cage (release/debug screenshots): foot has no
  titlebar and fills the tile, no bottom amber strip, Firefox full render,
  wallpaper upright outside windows, blur only inside translucent windows,
  border/radius clean.

## Audit of c0b2a55..202a2a3 (2026-12-22)

Rendering (`render.rs`, pixel tests on a surfaceless EGL context, skipped
when no EGL device exists):

- smithay texture shaders get `v_coords` in *texture* space, so the corner
  and backdrop masks need `tex_size` + `rect_loc` to find the window; they
  only worked for windows covering the whole output.
- The floating shadow measured distance from the padded rect and was never
  visible.
- Offscreen textures are `GL_REPEAT`: Kawase taps are clamped by hand.
- The workspace slide offset is logical (was physical, too far on HiDPI).
- While locked the scene holds only lock surfaces and the cursor.

State / protocols:

- `usable_zone` is the only place that reads the layer-shell zone; it is
  never empty or negative. Configures never carry a 0 size.
- `apply_layout` uses `send_pending_configure` (diff against the last
  configure sent, not the committed buffer).
- Input uses the same `geometry.loc` offset as rendering (`surface_origin`).
- Locked sessions: new windows and popup grabs cannot take the keyboard.
- Popups get frame callbacks; popup destroy / layer popup commits repaint.
- X11: tiled clients cannot resize themselves, drags are forwarded,
  override-redirect windows are not in taskbars, X server death removes its
  windows.
- Resizing a floating window smaller than 50 px no longer panics.

Runtime: failed config reload keeps the running config, config numbers are
clamped, spawned children are reaped, DRM frame errors are retried, IPC
titles are stripped of control characters.

Known and left alone:

- Corner cut-outs repaint the *wallpaper*, so a floating window over a tile
  shows wallpaper in its corners, and blur does not include windows below.
  Needs per-element clipping (niri-style).
- Not verified: DRM on real hardware, wlcs gate (no binary here).

## Setup and use (2026-12-22)

Owner decision: a crashed locker keeps the session locked, per spec.

- `session_lock.rs` owns the lock logic. `LockControl::holder` is the
  `ExtSessionLockV1` that locked the session; `locked && holder == None` means
  the locker died. A new lock request is accepted only in that state.
- The `ExtSessionLockV1` dispatch is implemented by hand instead of through
  `delegate_session_lock!`: smithay calls `unlock()` for every lock object,
  including one whose request was denied, so any client could have unlocked
  the session. Only requests from the holder are honoured now.
- `start_locker` runs `[lock] command` and is shared by the `lock` action, IPC
  `lock` and the built-in `ctrl+alt+l`. It refuses while a locker is alive and
  is debounced for 1 s. All other binds stay inert while locked.
- Locking switches to the first xkb layout (`LockControl::layout` remembers the
  old one, also across a locker crash) and unlocking restores it. Before that,
  swaylock inherited e.g. `ua` and PAM rejected the password. The test checks
  the `wl_keyboard.modifiers` group the locker receives.
- `BackdropCache` (`render.rs`) keeps the background and Kawase textures. The
  key is id/commit/geometry/src/alpha of the background elements plus the clear
  colour; blur additionally depends on radius and passes.
- `set_xwayland_scale` must run before the output scale changes and sends new
  pixel geometry to X11 windows, whose logical geometry did not change.
- `sora-session` is the only session entry point. It exports `SORA_SESSION=1`;
  the default autostart touches the user's D-Bus/systemd environment only when
  that is set, so a nested sora never does.
- `sora-session` ends a stale graphical session before starting sora and after it
  exits (`end_stale_session`): a killed compositor (Hyprland, sora) leaves
  `graphical-session.target` active, so `fumon` survived into sora and showed
  the old session's failed units. It stops the target, resets failed units that
  are `PartOf` it and unsets the display variables, but does nothing while
  the recorded `WAYLAND_DISPLAY` lock file is held (another live compositor).
  Verified in a separate `systemd --user` instance, not by a real re-login.
- `.desktop` files contain `@BINDIR@`, filled in by `install.sh`.
- Test note: `wtype` uploads its own keymap with arbitrary keycodes, so sora's
  keycode-based binds ignore it. Use a virtual keyboard with an evdev keymap.

Not verified: greetd/SDDM login, VT switching and DRM on real hardware; the
wlcs gate (no binary on this machine).

## Hyprland-parity binds (2026-12-22)

- `actions.rs`: directional focus/swap, `resize`, `togglesplit`,
  `togglepseudo`, special workspace, relative workspace switching. Geometry
  decisions (`neighbour`, `resize`, `toggle_split`) are pure, in `layout.rs`.
- The special workspace is not a real workspace index: members are floating
  windows with `special = Some(was_floating)`, minimized while hidden and
  moved to the active workspace when shown.
- Binds take `repeat` (driven by `Sora::key_repeat` and the loop timeout) and
  `locked` (only `spawn` runs on the lock screen; never an unlock path).
- `nested_modifier` replaces `super` under a parent compositor.
- With `grp:alt_shift_toggle` xkb turns the second key of Alt+Shift into
  `ISO_Next_Group`, so it is not a modifier; `group_mods` restores it for
  bind matching.
- Natural scrolling is applied once, in `pointer_axis`. libinput's own setting
  used to be enabled too, which cancelled it on DRM (not verified on hardware).
- `zwlr_screencopy` is v3 (`buffer_done`); `wf-recorder` refuses older ones.

## Animations (2026-12-22)

- `anim.rs` owns all of them (`Sora::step_animations`, `Sora::animating`).
  Springs are critically damped and solved exactly, so the curve is the same at
  any frame rate. The first step after idle is one frame long; it used to be
  the clamped 50 ms and skipped almost half of the animation.
- Only the picture moves. `entry.rect`/`loc`, input and configures take the
  final geometry at once; `entry.motion()` gives the visual rect. Growing tiles
  are clipped, not stretched; shrinking ones take their new size at once and
  only slide. Pointer drags never animate.
- The fade-in waits for the first buffer, so slow clients are animated too.
- Closing: the client's surfaces are gone by then, so every frame leaves a
  `WindowSnapshot` (texture handles, no copies) in the entry. `animate_close`
  moves it to `Sora::closing`. Closed tiles are drawn below their neighbours,
  floating ones on top; none while locked.
- A close *request* no longer fades the window: a client asking to save its
  document would have stayed invisible.
- Checked with grim frames under headless cage (open, `kill -9`, last window);
  not yet on DRM.

## Hover focus, OSD, IPC fixes (2026-12-22)

- `focus_hovered` runs on pointer motion only, so a still pointer never takes
  the focus back from the keyboard. It does not raise, and it is off while
  locked, during grabs/held buttons, over layers and while an exclusive layer
  (launcher) has the keyboard. `[input.mouse] focus_follows_mouse`.
- IPC: `keyboard` line (layout, Caps Lock) in `subscribe`; `keyboard next`.
- `sora-cli subscribe` never streamed: it half-closed the socket, which the
  server reads as "subscriber gone". Bars lived off a reconnect per second.
- smithay 0.7.1 kills a client that destroys its layer role object and then
  commits a null buffer (every hiding Quickshell popup).
  `CompositorHandler::new_surface` adds a hook that runs before that check.
- The OSD is `Osd.qml` of the demo shell, not compositor code. It listens to
  PipeWire, udev, UPower, NetworkManager, MPRIS and the IPC stream. Checked
  headless: volume, mute, output, layout, brightness. Not triggered: charger,
  low battery, network, media, Caps Lock, microphone.

## Configurable animations, real refresh rate (2026-12-22)

- `effects.rs` (pure) holds the `[animations]` settings and turns
  style + progress into a `Pose` (opacity + `Affine`); `anim.rs` runs the
  values; `render.rs` composes own pose, focus pulse and workspace pose in
  `WindowGroup::map`. A new style is one arm in `Animation::pose`.
- `AnimationsConfig::default()` is what sora did before the section existed,
  except that a tile now also glides when it becomes floating.
- Minimized/special windows and unmapped top/overlay layers leave their last
  picture behind (`Sora::closing`, `closing_layers`). Bottom/background layers
  and the lock screen are never animated.
- DRM picks the mode from a `[[monitor]]` rule naming the connector
  (`drm::pick_mode`; `"*"` is ignored, shipped configs use it for the window), else the fastest at
  the preferred resolution, at startup only. Nested output: parent's rate
  instead of a hard-coded 60 Hz.
- The owner's eDP-1 has a single 2880x1800 mode, 120.001 Hz, and already ran
  at it before this change. Compositing 4 windows at that size takes about
  0.8 ms (`cargo test --release frame_time -- --ignored --nocapture`).
- Checked with grim under headless cage: open, close, float, workspace, layer
  in/out. Unit-tested only: minimize, special, fullscreen, pulse, dim. Not
  verified: the new build on DRM, a nested 120 Hz parent, the wlcs gate (no
  binary on this machine).

## 120 Hz on DRM, fullscreen over bars, touchpad scrolling (2026-12-22)

- `drm.rs` allowed only `Linear` scanout buffers: it compared the render node
  with the primary node of the same GPU, which are never equal. On the owner's
  machine compositing took about 9 ms of GPU time per frame (`drm-engine-render`
  in `/proc/<pid>/fdinfo`), so every second vblank was missed: clients got 60
  frame callbacks per second at 120 vblanks. The same scene in a 2880x1800
  AB30 buffer: 3.0-3.3 ms linear, 0.6 ms tiled. The `frame_time` benchmark
  renders into a texture and does not see this.
- A fullscreen window is raised and hides all layers except overlay ones and
  those with exclusive keyboard focus (`fullscreen_active`, `below_fullscreen`),
  for drawing and for input.
- Input times are milliseconds now (`time_msec`; `time()` is microseconds).
  Lifted fingers are sent as `axis_stop`. `refresh_pointer_focus` runs every
  tick, so scrolling works after the surface under a resting pointer changed.
- Not verified: the new build on DRM, scrolling in a real browser.

## Built-in lock screen (2026-12-22)

- `crates/sora-lock` is a separate `ext-session-lock-v1` client (SCTK, tiny-skia,
  cosmic-text); the compositor only knows it as the first default locker, looked
  up next to its own binary, then in `PATH`. It parses `[lock]` itself: a bad
  value falls back to its default and never prevents locking.
- It locks before loading config, fonts and picture. PAM runs on a thread, keys
  are ignored meanwhile, an empty Enter never reaches PAM (faillock).
- No PAM service file (`sora-lock`, `swaylock`, `login`) means no lock at all:
  the `other` service would reject everybody.
- Texts are in `i18n.rs`; a language is one more `Lang` variant.
- Checked in a headless cage with a virtual keyboard and `/etc/pam.d` replaced
  through `bwrap`: wrong/right password, layout switch, Caps Lock, SIGKILL and
  relock, hidden field, uk/ja/es, custom command, `command = ""`.
- Not verified: the real password, DRM, more than one output. The owner's own
  config prefers `sora-lock` and falls back to swaylock.

## Wallpaper picker and theme (2026-12-22)

- `crates/sora-wallpaper` does everything (`palette.rs` is pure, OKLCH);
  `examples/quickshell-sora-wallpaper` is only the picker window and calls it back through
  `$SORA_WALLPAPER`. The picker runs from the install or checkout directory, not
  from `~/.config`, so updates reach it.
- `config::apply_theme` copies three colours from `theme.toml` and nothing else:
  a colour scheme must not run commands. `theme.toml` lies in the watched
  directory; everything else goes to `theme/`, which is not watched.
- `reload_config` sets layout mode and keymap only when they changed in the
  file; otherwise every new wallpaper would reset them.
- swaybg and kitty are found through `/proc/*/environ` (same `WAYLAND_DISPLAY` and
  `XDG_RUNTIME_DIR`), so other sessions are never touched. swaybg cannot tell
  when it has drawn, hence the fixed second before the old one is stopped.
- `Theme.qml` exists twice (demo bar, picker): Quickshell configs are separate
  directories. It retries while `colors.json` is missing, which is not watched.
- `dunstctl` activates a second dunst through D-Bus if none runs yet; check
  `busctl --user status org.freedesktop.Notifications` first.
- Checked in a headless cage with keys: restore, pick, search, random, two at once,
  broken file, live colours of bar, borders, kitty, fuzzel, dunst, lock screen.
  Not verified: DRM, mouse input.
- Picker redesign: composition after Caelestia's launcher (own code: Caelestia is
  GPL, sora MIT), look after sora itself. `pick` passes `[appearance]` border width and
  radius in the environment. The preview is a background-layer window mapped after
  swaybg; the new swaybg maps above it, so applying does not flicker. Mouse, wheel,
  errors and a bar at the bottom were checked in a headless cage.
- Colour preview: `sora-wallpaper preview` runs as long as the picker and takes
  paths on stdin. It writes only `theme.toml` and `colors.json` and puts the old
  contents back at the end of the input, so a crashed picker leaves nothing behind.
  It does not restore over a theme that `set` wrote meanwhile. The picker applies
  only when every line is answered, or a late preview would win.

## Dragging tiles (2026-12-22)

Design: `docs/superpowers/specs/2026-12-22-tile-drag-design.md`.

- `drag.rs` holds all pointer grabs (moved out of `state.rs`). A lifted tile is a
  floating window until `end_drag` puts it back, so close, minimize, workspace
  moves and the special workspace need no special case.
- Every way a drag ends must go through `end_drag`; `drag = None` on a lifted
  tile would leave it floating.
- `swallowed_buttons` pairs releases with presses clients did not get.
- Lifting drops the tile's split ratio: put back in the same place it gets 0.5.
- Verified live in a headless cage: `zwlr_virtual_pointer_v1` and
  `zwp_virtual_keyboard_v1` drive the nested sora, `grim` takes the pictures.
  This is the way to test pointer input on a machine without ydotool/wlrctl.
- Not run: the wlcs gate, a native DRM session.

## sora-shell (2026-12-22)

Design: `docs/superpowers/specs/2026-12-22-shell-design.md`.

- `shell/` is a separate Quickshell program with its own code (Caelestia is GPL).
  Singletons hold state (`Theme`, `Sora`, `System`, `Notifications`, `Panels`,
  `Recorder`, `Weather`); `Drawer.qml` is the frame of every panel, `Edge.qml` the
  strip that opens one. `Panels.pinned` tells a panel opened on purpose
  (keyboard, click outside closes) from one opened at the edge (closes on leave).
- `Theme.qml` reads `[appearance]` and `[shell]` from `config.toml` by lines.
- Edge strips are on the Top layer, so fullscreen windows keep their edges.
- It owns `org.freedesktop.Notifications`: dunst must not run beside it.
- `Ai.qml` + `ai-usage` (Python, stdlib): local server state after two failed
  checks, tokens from `~/.claude/projects` and opencode's database, read only.
  The five-hour reset is estimated. Checked with a fake server; the OpenRouter
  balance was not checked with a real key.
- `emoji.txt` is generated from Python's `unicodedata`.
- Left panel: `System.qml` keeps two minutes of CPU and traffic (real devices only, a
  VPN would count twice) for `Graph.qml`. `Processes.qml` reads /proc only while the
  panel is open; percent is of the whole machine, memory is `RssAnon`, and children
  with the same executable count as their first ancestor (browser helpers).
- `[[layer_rule]]` (`config.rs` `LayerRule`, `anim.rs` `track_layers`): with
  `layer_open = slide` sora slid the full-screen panel surfaces from the top while
  the shell slid the panel from the side. The rule is generic; the core knows no
  shell. The stand did not show it, because `layer_open` is off by default: test
  the shell with these animations on as well. Restarting or reloading is not needed
  for the rule, it is read when a surface appears.
- Window switcher: `switcher.rs` (order, keys, `arrange`), drawn by `switcher_panel` and
  `draw_overlay` in `render.rs`. No titles: the core renders no text. Frame callbacks go
  to all listed windows while it is open, so windows of other workspaces move too.
  The wlcs gate was not run after the switcher and touch changes (no wlcs binary here).
- Touch: `touch.rs`. The seat has `wl_touch` only while a touch screen is plugged in.
  Taps up to 8 px from an edge hit a thin layer surface there. Checked with a Wayland
  client in the tests and with sora-shell and injected touches; never on real hardware
  (this machine has no touch screen). No gestures, no on-screen keyboard.
- Video wallpaper: `examples/quickshell-sora-wallpaper-video`, a process of its own above
  swaybg with the still picture, found again by `SORA_WALLPAPER_VIDEO` in its
  environment. Measured in cage at 1080p30 on Meteor Lake, share of one core: VP9 and AV1
  10 % (VA-API), GIF 5 %, H.264 25 % (this driver has no H.264). Nested sora has no
  dmabuf: there clients draw on the CPU, numbers from it mean nothing. Not measured: the
  GPU cost of redrawing backdrop and blur for every video frame on the real screen.
- Lyrics: `Media.qml` picks the player, `Lyrics.qml` finds and follows, `Karaoke.qml`
  shows. Checked with lrclib.net (a J-pop song) and a local file. LRCLIB has most
  Falcom Sound Team jdk songs without synchronised lyrics. QML has no `matchAll`.
- Edges open after 500 ms. The `HoverHandler` that keeps a peeked panel open must be
  an ancestor of the buttons: as a sibling below them it lost the hover on every
  button, and the panel closed under the pointer.
- Top panel and motion (design: `docs/superpowers/specs/2026-12-22-shell-top-panel-design.md`):
  `Top.qml` took clock, calendar, media and weather from `Dashboard.qml`, which is
  now only as high as its content. `Motion.qml` holds the durations; `Spring.qml` is
  a critically damped spring solved per frame (Qt's `SpringAnimation` steps by 16 ms,
  uneven above 60 Hz) and moves panels, folds (`Fold.qml`) and the OSD; `Cards.qml`
  animates notification lists, `Tint.qml` colours. The popup window has the full
  height and a mask, so it is not resized while cards move; `RetainableLock` keeps
  the text of a notification that was closed. Checked in the cage: frames of a
  panel reversed on the way, popups closed by their program, 1280x720. Not checked:
  screens above 60 Hz, the lists with real networks.
- Test it with `dbus-run-session` in the headless cage and **without the system
  bus** (`DBUS_SYSTEM_BUS_ADDRESS` to nowhere, stubs for `systemctl` and
  `brightnessctl`): a click in the sidebar would change the owner's real Wi-Fi.
  Under cage sora's window is a few pixels smaller than the output; aim inside it.
- Checked that way: hover open/close on both sides, pinning, click outside, popups,
  history, clear, program search, calculator, emoji, commands, media. Not verified:
  joining Wi-Fi, pairing Bluetooth, volume sliders, tray, recording, weather
  answers, the session actions, DRM.

## Themes, presets, settings (2026-12-22)

Four steps asked for by the owner; `config.toml` must never be written.

1. **Layers and light/dark** (done): crate `sora-config`. `overrides.toml` is merged
   over `config.toml` in sora, sora-lock, sora-wallpaper and `Theme.qml`; writers hold a
   lock on the directory. sora works out light/dark (`App::follow_theme_mode`) and starts
   `sora-wallpaper restore`, which writes the colours first and draws afterwards, and
   does nothing for what is already on the screen. `gsettings` is only touched when
   `theme_mode` is set: dconf is shared with the owner's other sessions.
   The stand uses `GSETTINGS_BACKEND=keyfile`.
2. **Touch** (done): `Sora::touch_position` maps through `[input.touch] transform` or the
   transform of the output (always normal: output rotation is not implemented). Swipes
   live in `Edge.qml`: the strip keeps the finger that came down on it. Checked with
   touches injected through a throwaway IPC command, never on real hardware.
3. **Presets** (done): `sora-config/src/presets.rs`; applying one writes the keys of `LOOK` to
   `overrides.toml` and removes those of the last one. `clyde` has no picture on purpose:
   the owner's wallpaper is not ours to publish. sora-wallpaper adds the pieces for
   kitty, btop and fastfetch. No btop or fastfetch config of the user is edited.
6. **Opening of windows** (done): `WindowEntry::ready` hides a tile until its buffer has the size of the
   tile or `PATIENCE` (0.5 s) is over; `layout_held` keeps the others in place meanwhile; a shrinking
   client gets its configure when the motion ends (`late_configure`), so the edge never leaves a hole.
   Test clients never resize, so `toplevel_buffered` makes them old. `AnimationsPage.qml` edits it all.
5. **Bar of one's own** (done): `Look.qml` reads `[shell.bar]` and knows all modules; `Bar.qml`
   places three groups, `BarModule.qml` has the modules, `BarItem.qml` the text/icon box.
   Orders are strings with spaces, because `Theme.parse` reads single lines only. Sliders
   ignore the wheel on purpose: it scrolled pages and changed values on the way.
4. **Settings window** (done): `Settings.qml` with one `*Page.qml` per section; `Config.qml` is
   the only place that starts `sora-config` (one after the other, sliders merged) and then
   `sora-cli reload`. Recording keys uses keyboard-shortcuts-inhibit, so sora lets them through.
   `DrmBackend::follow_mode` changes the KMS mode between frames, tested by the kernel first.
   **Not checked on hardware**: mode change on DRM, tap-to-click on a real touchpad. The wlcs
   gate was not run (no binary here); fixed-size windows floating is new behaviour for it.

## Parity with other shells (branch `shell-parity`, 2026-12-23)

Goal: nothing missing for people coming from illogical-impulse, Caelestia or Noctalia.
`docs/PARITY.md` has a row per feature, `STATUS.md` the decisions and what was never tried for real.

- **In the compositor**: `idle.rs`, `night.rs`, `overview.rs`, `zoom.rs`, `gestures.rs`, `screens.rs`, pinned
  windows, `virtual-keyboard-v1`. They must work without the shell and cost nothing while unused.
- **Several screens**: the fields of `Sora` are the *current* screen; the others wait in `Sora::screens` and
  are swapped in by `on_screen`, `each_screen` and `on_output`. New state that belongs to a screen must be
  added to `Screen` and `swap_screen`. In `drm.rs` a `Head` is a display; `Rescan` waits up to 300 ms for
  frames on their way before it looks for displays, and no new frames start meanwhile.
- **Rounded corners** are cut in the shader of the window (`with_corners` in `render.rs`); the old mask over
  the wallpaper remains for surfaces of one plain colour, which have no texture.
- **Shell**: one `pragma Singleton` per matter (`Shots`, `Chat`, `Desk`, `Agenda`, `Displays`, `Translator`,
  ...) and one file per panel. No polling: programs run while somebody looks. What is secret (keys, passwords,
  private addresses) goes to programs through stdin, never as an argument. `ics.js` is plain JavaScript with
  a test for node.
- `Theme.settings` is a flat map (`"shell.dock.show"`). QML here lacks `Object.fromEntries`, `flatMap`,
  `matchAll` and `??=`; names of our types must not be those of QtQuick (`Translate`).
- A new default bind goes into `sora-config/src/binds.rs` **and** `examples/config.gruvbox.toml`; a test compares.
- `client_compositor_state` and `locked()` in `state.rs` never panic: a client must not end the session.

## File map

- `shell/` — `sora-shell`: `shell.qml` (entry, IPC), one file per part

- `crates/sora-wallpaper/src/` — `main` (commands, swaybg), `library` (folder,
  thumbnails), `palette` (colours), `theme` (generated files)

- `crates/sora-lock/src/` — lock screen: `main` (Wayland), `draw`, `entry`,
  `auth` (PAM), `settings`, `i18n`; `packaging/sora-lock.pam` — PAM service

- `crates/sora/src/effects.rs` — animation config, styles, curves

- `crates/sora/src/actions.rs` — directional/resize/special workspace actions
- `Cargo.toml` — workspace root
- `crates/sora/src/main.rs` — setup, calloop event sources
- `crates/sora/src/app.rs` — shared state, tick, config reload, autostart
- `crates/sora/src/input.rs` — input handling, keybinds, spawn
- `crates/sora/src/drm.rs` — native DRM/libinput backend
- `crates/sora/src/xwayland.rs`, `screencopy.rs`, `idle_notify.rs` — protocols
- `CHANGELOG.md` — changes per release; `docs/assets/` — README images
- `crates/sora/src/render.rs` — GLES scene, rounded corners, borders, blur, winit frame
- `crates/sora/src/drag.rs` — pointer grabs: lift/drop tiles, tile borders, floating move/resize
- `crates/sora/src/state.rs` — compositor state, window map, protocol handlers, focus
- `crates/sora/src/session_lock.rs` — ext-session-lock: ownership, crash handling, locker restart
- `packaging/install.sh` — one-step installer; `packaging/sora-session.sh` — session wrapper
- `crates/sora/src/layout.rs` — spiral/master/grid layout engine (pure logic + tests)
- `.github/workflows/ci.yml` — fmt + clippy + build
- `AGENTS.md` — agent workflow rules, invariants, gotchas
- `STATUS.md` — code audit findings, open bugs, and tech debt tracker
- `examples/config.gruvbox.toml` — default config installed for users (warm Gruvbox/amber)
- `HANDOFF.md` — this file
- `PLAN.md` — pointer to roadmap + handoff
## X11 menus (2026-12-23)

- smithay 0.7.1 measures an X11 window on `CreateNotify` with the scale cut to an integer
  (`client_scale as i32`), so at 1.5 it is 1.5 times too large and too far away until the
  first `ConfigureNotify`, which menus often never get. `xwayland.rs::created_geometry`
  undoes it; the `Measured` mark says that smithay has it right. Ask
  `WindowEntry::geometry`, not `window.geometry()`, for the size of a menu.
- Override-redirect windows are drawn as they are (`WindowGroup::menu`): no frame, shadow,
  round corners or blur, as Chromium leaves transparent margins around its menus.
- Checked with Xwayland in a headless cage at scale 1.0 and 1.5, before and after.
