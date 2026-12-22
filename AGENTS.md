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
cargo test                        # unit tests (layout engine, config parser)
cargo build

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
    main.rs               event loop, input routing, render passes, keybind dispatch
    state.rs              protocol handlers, window map, focus, layout glue
    session_lock.rs       ext-session-lock ownership, locker restart
    layout.rs             pure dwindle/spiral engine — NO wayland deps, unit-tested
    zwlr_toplevel.rs      zwlr-foreign-toplevel-manager server
    ipc.rs                unix-socket control interface (one line in, one line out)
    config.rs             TOML config + defaults (~/.config/sora/config.toml)
    effects.rs            [animations] config, styles, curves — pure, unit-tested
    anim.rs               runs the animations (springs, motions, last pictures)
  sora-cli/             thin IPC client
  sora-wlcs/             conformance gate harness (out-of-process cdylib)
  test-client/           protocol probes: --lock, --toplevels, --inhibit
examples/
  quickshell-sora-demo/ demo bar shell (Quickshell) — lives outside the
                        compositor by design; shells are never compiled in
```

Data flow: winit backend → smithay input machinery → `state.rs` (owns the
window map) → pure `layout.rs` decides geometry. Render passes draw
windows, layer surfaces, focus borders, then the lock screen on top.

## Key invariants — do not break these

- **Core only**: sora is the compositor + IPC. Bars, launchers, lock
  screens are external shells coupled via Wayland protocols and the IPC
  socket. Never add shell-specific code to the compositor.
- **`layout.rs` stays pure**: no wayland/smithay-runtime imports in it;
  every layout change needs a unit test.
- **Keycode boundary**: smithay delivers xkb keycodes (evdev + 8).
  `main.rs` converts back with `saturating_sub(8)` before matching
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
- **IPC is line-oriented**: one request per connection, one response
  line. Keep `sora-cli` a thin pass-through; no logic in the client.

## Never disturb the user's session

The owner develops nested: sora runs inside their parent compositor.

- The wlcs gate already handles this: it spawns the real `sora` binary
  under a **headless cage parent** (`run.sh`). Keep it that way; the gate
  must never open windows on the owner's display.
- When restarting the nested stand for manual checks, kill only exact
  process names (`pkill -x sora`, `pkill -x kitty`, …). **Never use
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
- **Fractional scaling** comes from the parent window; single monitor
  only (winit backend is windowed — true multi-monitor needs a DRM
  backend, planned backlog).
- Backlog (deliberately out of scope): blur, Xwayland, portal/screen
  sharing, input injection for wlcs pointer tests.

## Docs map

- `README.md` — full English docs (purpose, config guide, IPC reference)
- `docs/README.{uk,ja,es}.md` — translations; **update all four when
  user-facing behaviour or config changes**
- `HANDOFF.md` — decision log, verified behaviour, known limitations,
  file map
- `crates/sora-wlcs/conformance/expected-failures.txt` — allowlist with
  justifications