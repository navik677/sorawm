# Top panel and smoother motion: implementation plan

> **For agentic workers:** use superpowers:executing-plans, task by task.

**Goal:** a top panel with clock, calendar, media and weather, and one smooth motion for the whole shell.

**Architecture:** `Motion.qml` (singleton) holds durations and curves; `Drawer.qml` and `Edge.qml` learn the edge `top`; `Top.qml` takes the cards out of `Dashboard.qml`.

**Tech stack:** Quickshell 0.3.1, Qt 6 QML. **Spec:** `docs/superpowers/specs/2026-12-22-shell-top-panel-design.md`

## Global constraints

- Everything is in `shell/`; the compositor does not change. Comments and docs in English.
- About 450 ms in, 300 ms out. Input is never delayed.
- Tests run in a headless cage with a throwaway `HOME`, `dbus-run-session`, no system bus. The owner's session is not touched.

## Review focus

- Reopened while closing: turns around from where it is, no jump.
- The pointer brushes the top edge, or touches it outside the middle third: nothing opens.
- Screen narrower than the panel: it shrinks to the screen, nothing overlaps.
- A program closes its own notification: the card still leaves smoothly, with its text.
- Several popups expire together: all leave, none stays behind invisible and clickable.

## Tasks

QML has no unit tests here: each task is proved in the stand, by the log without
warnings, by screenshots, and by frames taken during a movement.

- [x] **1. Motion and panels.** `Motion.qml`; `Drawer.qml`: edge `top`, smooth turn-around, content fades in after the frame. `Edge.qml`: `property string edge` instead of `right`; `top` covers the middle third.
- [x] **2. Top panel.** `Top.qml` (`name: "top"`), `Panels.names`, clicks on the bar, `Dashboard.qml` without the moved cards, `sora-shell` usage text.
- [x] **3. Popups, lists, highlights.** Popups enter, leave and move over; Wi-Fi and Bluetooth lists unfold; hover, selection, workspaces, OSD.
- [x] **4. Docs.** Four READMEs, `CHANGELOG.md`, `HANDOFF.md`, `AGENTS.md` if needed; `cargo fmt --check`, `clippy`, `test`.
