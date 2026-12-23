# AGENTS.md — guidance for AI coding agents working on sora

`sora` is a tiling Wayland compositor with animations, written in Rust on
top of [smithay](https://github.com/Smithay/smithay) 0.7. This file tells
an agent how to work in this repository safely and idiomatically. Read it
before making changes; keep it up to date when conventions change.

## Ground rules

- **Commit after every completed step.** A step is one validated unit:
  build + fmt + clippy + tests green *before* the commit. Clear
  English commit messages, imperative mood.
- **Pushing to `origin/main` is allowed** (explicit owner instruction,
  2026-12-20; the repo is public at https://github.com/navik677/sorawm).
  Never force-push and never rebase published history.
- **Conversation language**: the repo owner speaks Ukrainian — reply to
  them in Ukrainian. **Code, comments, docs, commit messages: English.**
- **Keep `HANDOFF.md` current** after each step (done / next / file map).
  It is the operational memory of this project; `PLAN.md` points at the
  roadmap.
- **Never delete files or run destructive git commands** without asking
  the owner first. Treat unexpected files as the owner's work.
- **Don't touch secrets** (`.env`, keys, tokens) and don't disturb the
  owner's running Wayland session (see *Never disturb the user's session*
  below).

## Commands

```sh
# Validators — all must be clean before reporting done
cargo fmt
cargo clippy --all-targets        # expect zero warnings
cargo test                        # layout, config, IPC, state, render tests
cargo build
node shell/tests/ics.test.mjs     # calendars of the shell

# Run nested (inside the owner's existing session)
./target/debug/sora               # logs: RUST_LOG=sora=debug ./target/debug/sora
WAYLAND_DISPLAY=sora-0 foot       # point clients at sora's socket

# wlcs conformance gate (~25 min — run it in the background; needs a
# prebuilt wlcs binary; spawns a headless cage parent, never touches the
# user's session)
WLCS_BIN=/path/to/wlcs bash crates/sora-wlcs/conformance/run.sh
```

CI (GitHub Actions) runs fmt + clippy (`-D warnings`) + build + tests on
every push; a red CI run is a bug — fix it before starting new work.

## Architecture

```
crates/
  sora/                 the compositor (core only — see philosophy below)
    main.rs               setup and calloop event sources
    app.rs                shared state, tick, config reload, autostart
    drag.rs               pointer drags: lift/drop tiles, borders, floating windows
    drm.rs                native backend: DRM/KMS, libinput, libseat
    input.rs              pointer/keyboard input, keybind dispatch, spawn
    switcher.rs           alt+tab: order of windows, places of thumbnails, keys
    touch.rs              touch screens: focus, popups, edges
    actions.rs            directional focus/swap, resize, special workspace
    render.rs             GLES scene, corners, borders, shadows, blur
    state.rs              protocol handlers, window map, focus, layout glue
    session_lock.rs       ext-session-lock ownership, locker restart
    layout.rs             pure spiral/master/grid engine — NO wayland deps, unit-tested
    xwayland.rs           Xwayland and X11 windows
    screencopy.rs         zwlr-screencopy
    night.rs              night light: schedule, colour temperature, fade
    idle.rs               [idle]: lock, screen off, suspend, `awake`
    idle_notify.rs        ext-idle-notify
    zoom.rs               magnifies the screen around the pointer
    screens.rs            several screens: the current one, crossing, places, unplugging
    overview.rs           all workspaces at once, zoom, dragging windows between them
    gestures.rs           touchpad: swipe, pinch; the rest goes to the programs
    zwlr_toplevel.rs      zwlr-foreign-toplevel-manager server
    ipc.rs                unix-socket control interface (one line in, one line out)
    config.rs             TOML config + defaults (~/.config/sora/config.toml)
    effects.rs            [animations] config, styles, curves — pure, unit-tested
    anim.rs               runs the animations (springs, motions, last pictures)
    test_support.rs       headless Wayland client harness for tests
  sora-cli/             thin IPC client
  sora-config/          layers config.toml < overrides.toml, theme mode, bind table; the CLI writes overrides
  sora-lock/            lock screen: separate ext-session-lock client, PAM (FFI in auth.rs)
  sora-wallpaper/       sets the wallpaper, writes the colour theme derived from it
  sora-wlcs/            conformance gate harness (out-of-process cdylib)
  test-client/          protocol probes: --lock, --toplevels, --inhibit
packaging/              installer, login session, portal preferences
shell/                  sora-shell: bar, dock, launcher, panels, notifications, OSD, screenshots, polkit
                        agent, settings; one file per part, `pragma Singleton` files hold the state
                        (Quickshell; separate program, needs only sora-cli)
presets/                clyde, gruvbox, ascii-cyber (pictures drawn for sora)
examples/
  quickshell-sora-demo/ demo bar shell (Quickshell) — lives outside the
                        compositor by design; shells are never compiled in
```

Data flow: winit (nested) or libinput (native) → smithay input machinery → `state.rs` (owns the
window map) → pure `layout.rs` decides geometry. Render passes draw
windows, layer surfaces, focus borders, then the lock screen on top.

## Key invariants — do not break these

- **Core only**: sora is the compositor + IPC. Bars, launchers, lock
  screens (`sora-lock` too) are external programs coupled via Wayland protocols and the IPC
  socket. Never add shell-specific code to the compositor.
- **`layout.rs` stays pure**: no wayland/smithay-runtime imports in it;
  every layout change needs a unit test.
- **Keycode boundary**: smithay delivers xkb keycodes (evdev + 8).
  `input.rs` converts back with `saturating_sub(8)` before matching
  config key names. Never compare raw keycodes across that boundary.
- **No configure at map time**: sora deliberately never sends a
  placeholder configure when a toplevel maps; the first configure carries
  the real tile geometry from the layout pass. Sending a 0×0 (or any)
  configure on map makes CSD clients escape tiling (they answer with
  `xdg_toplevel.set_maximized`). If you touch this, re-verify with a
  `WAYLAND_DEBUG=1` client trace *and* re-check the wlcs allowlist
  (`XdgToplevelStableConfigurationTest.defaults` and
  `XdgToplevelStableTest.wm_capabilities_are_sent` are expected
  failures *because of* this decision).
- **wlcs allowlist discipline**: every entry in
  `crates/sora-wlcs/conformance/expected-failures.txt` needs a written
  justification; stale entries (tests that now pass) are flagged by
  `run.sh`. Never add an entry to make the gate green without documenting
  why the failure is deliberate.
- **Window states are client-driven**: `xdg_toplevel` maximize/fullscreen/
  minimize requests are always honored (a startup guard that ignored them
  broke foreign-toplevel conformance tests — history in HANDOFF).
- **A locked session stays locked**: only the client holding the lock may
  unlock it. A dead locker, IPC or a keybind may at most start a new locker.
- **`config.toml` is the user's**: no program writes it. What programs change goes
  to `overrides.toml` through `sora_config::Overrides`; everything that reads the
  config goes through `sora_config::read` (`Theme.qml` layers the two itself).
- **IPC is line-oriented**: one request per connection, one response
  line. Keep `sora-cli` a thin pass-through; no logic in the client.
  `sora-cli preset ...` is the one exception: it starts `sora-config`, which works
  on files and needs no running compositor.
- **Presets are untrusted**: only the keys in `presets::LOOK` are taken over, and
  pieces for other programs are filtered. Never let one run a command.

## Never disturb the user's session

The owner may be logged in to a native `sora --drm` session or run sora nested
in another compositor. Check with `pgrep -a sora` before touching processes.

- The wlcs gate already handles this: it spawns the real `sora` binary
  under a **headless cage parent** (`run.sh`). Keep it that way; the gate
  must never open windows on the owner's display.
- When restarting the nested stand for manual checks, kill only the
  PIDs you started: `pkill -x sora` would also end a native session. **Never use
  `pkill -f` patterns that can match your own shell** — this has killed
  the agent's shell once (exit 143).
- Verify visual changes with screenshots you look at yourself
  (`grim out.png` inside the nested session), not by guessing.

## Gotchas

- **kitty pins window state**: `~/.cache/kitty/main.json`
  (`"window-state"`) is restored on every start; a stale `"maximized"`
  entry masquerades as a compositor bug. Check it before debugging tiling.
- **Server-side decorations**: sora serves `zxdg_decoration_manager_v1` and
  always answers `Mode::ServerSide`; clients must not draw CSD titlebars
  (the thin SDF border is the decoration). Tiled windows also advertise the
  `tiled_*` xdg states so clients like foot fill the tile exactly.
- **Workspace indices**: bind digits are human-facing (alt+1 = first
  workspace) but `arg` and IPC indices are 0-based.
- **Scale** defaults to the parent window's when nested and to 1.0 on DRM.
  Refresh rate, scale and touchpad settings change live (`DrmBackend::follow_mode`).
  No multi-GPU. `SORA_NESTED_SCREENS=2` splits a nested window into two screens.
- **Several screens**: `state.output`, `output_size`, `active_workspace` and the like
  are those of the *current* screen. What must happen on all of them goes through
  `each_screen`; coordinates are always local to a screen.
- Backlog: a built-in screen-sharing portal,
  input injection for wlcs pointer tests.

## Docs map

- `README.md` — full English docs (purpose, config guide, IPC reference)
- `docs/README.{uk,ja,es}.md` — translations; **update all four when
  user-facing behaviour or config changes**
- `CHANGELOG.md` — user-facing changes per release
- `docs/assets/` — screenshots and the README animation. Record them in a
  headless cage with a throwaway `HOME`, never from the owner's desktop.
- `STATUS.md` — verification baseline and open work
- `HANDOFF.md` — decision log, verified behaviour, known limitations,
  file map
- `crates/sora-wlcs/conformance/expected-failures.txt` — allowlist with
  justifications