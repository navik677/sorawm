# Lock Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans.

**Goal:** `sora-lock`, a lock screen with a visible password field and layout.

**Architecture:** new crate `crates/sora-lock`; pure modules (settings, texts,
password entry, drawing) under a thin SCTK client. PAM runs on its own thread.
sora only changes which command it starts by default.

**Tech Stack:** smithay-client-toolkit 0.19, tiny-skia, cosmic-text, image, libpam.

**Spec:** `docs/superpowers/specs/2026-12-22-lock-screen-design.md`

## Global Constraints

- No locker code in `crates/sora`; `sora-lock` reads the same config file.
- Bad settings fall back to defaults one key at a time.
- fmt, clippy `-D warnings`, tests and build are clean before each commit.

## Review Focus

- Enter on an empty field: no PAM attempt (it would count towards faillock).
- No PAM service for us: exit before locking, never lock without a way out.
- Corrupt or missing picture: colour background, the lock still works.
- Tiny output or very long password: no panic, dots stay inside the field.
- Keys typed while a password is being checked: ignored, not mixed in.

### Task 1: `sora-lock`

Files: `crates/sora-lock/src/{main,settings,i18n,entry,auth,draw}.rs`, workspace
`Cargo.toml`, CI (`libpam0g-dev`).

- [ ] `settings.rs`: `Settings::parse(&str) -> Settings`; tests: defaults,
  each switch, one bad value keeps the others, broken TOML gives defaults.
- [ ] `i18n.rs`: `Lang::from_locale(&str) -> Option<Lang>`, `texts()`,
  `date(weekday, day, month)`; tests: `uk` gives `вівторок, 22 грудня`, `en`
  gives `Tuesday, December 22`, unknown gives none.
- [ ] `entry.rs`: `Entry::key(..) -> Option<password>`; tests: typing, backspace
  on multibyte, clear, empty Enter, busy.
- [ ] `auth.rs`: `check(service, user, password)`; tests against a private PAM
  directory: right password accepted, wrong one and missing service rejected.
- [ ] `draw.rs`: `render(..)`; tests: switches change pixels, all off leaves the
  background, tiny sizes do not panic.
- [ ] `main.rs`: lock at once, load the picture on a thread, unlock on success.

### Task 2: start it from sora, install it, document it

Files: `crates/sora/src/{config,session_lock}.rs`, `packaging/`, example
configs, four READMEs, CHANGELOG, STATUS, HANDOFF, AGENTS.

- [ ] Default command prefers `sora-lock` next to the `sora` binary, then in
  `PATH`, then the other lockers. Tests: default, override, `""`.
- [ ] Installer: binary, `/etc/pam.d/sora-lock`, uninstall.
- [ ] Verify in a headless cage with real keys and a private PAM directory:
  wrong password, layout switch, unlock, kill, custom command. Look at the
  screenshots.
