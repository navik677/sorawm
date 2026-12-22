# sora-shell: a complete desktop shell

**Intent.** One program instead of bar + OSD + dunst + fuzzel menus, so that
everything looks and behaves alike. Content in the spirit of Caelestia, look of
sora: square outlined boxes, monospace text labels, colours from the wallpaper,
corners and border width from `[appearance]`.

## Behaviour

- **Bar** at the bottom: workspaces, active window, date and time, tray, keyboard
  layout, power profile, CPU, memory, battery, brightness, volume, network,
  notifications, session. A click opens the matching panel, the wheel changes values.
- **Hidden sidebars** open when the pointer touches the edge of the screen and
  close when it leaves them. Opened by a click or a key they stay until Esc, a
  click elsewhere or the same key.
  - left: clock, calendar, media, system load, weather
  - right: Wi-Fi, Bluetooth, do not disturb, recording, sliders, notifications
- **Launcher**: programs; `=` calculator, `;` clipboard, `:` emoji, `>` commands
  (among them the wallpaper picker).
- **Notifications** as popups with a history; **OSD**; **session menu**.
- Settings in `[shell]` of config.toml: `edges = true`, `city = ""`. Weather asks
  open-meteo.com and only when a city is set.

Non-goals: settings window, lyrics, visualiser. The lock screen stays `sora-lock`,
which does not depend on the shell.

## Approaches

1. Grow the demo bar: it is meant to be a small example.
2. Adapt Caelestia: GPL, bound to Hyprland and its own C++ plugin.
3. **Own Quickshell program in `shell/`** (picked), started and controlled by
   `sora-shell`. It uses only Wayland protocols, D-Bus services and `sora-cli`.
