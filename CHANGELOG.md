# Changelog

## Unreleased

### Fixed

- A fullscreen window has no frame and no round corners.
- Menus of X11 programs have no frame, shadow or blur around them, and are where they
  belong when the scale is not a whole number. So are new dialogs.

### Changed

- The presets `clyde` and `gruvbox` and the default configuration leave less space around windows.

### Added

- Rounded windows are really cut at the corners: over another window the wallpaper showed there. The overview rounds them, too.
- The `plain` bar has an edge around its letters, so it can be read on bright wallpapers.
- **Appointments** in the top panel, from ics files, folders or https addresses: `[shell] calendars`.
- **Translate** in the launcher: `@` and the words, then Enter (`translate-shell`, or the model of the chat).
- **Which song is playing**: the launcher and the top panel ask `songrec`.
- **On-screen keyboard**: `sora-shell keyboard` or KEYS in the right panel, with `wvkbd`. sora now serves `virtual-keyboard-v1`, so `wtype` works, too.
- **Brightness of displays with a cable** in the right panel, with `ddcutil`.
- **Sound as bars** in the top panel, when `cava` is installed.
- **To-do list, notes and timer** in a panel (`alt+u`), and the running timer on the bar.
- **Clock on the wallpaper** with date and weather: `[shell] desktop_clock`, Settings > BAR.
- **Zoom**: `alt+=` and `alt+-` magnify around the pointer (`zoomin`, `zoomout`, `sora-cli zoom 2`). Screenshots stay as they are.
- **Graphics card** in the left panel, for AMD and Intel.
- **Own modules on the bar**: `[shell.module.NAME]` shows what a command says, every so many seconds or whenever it says something.
- **Answer in the notification**, for programs that offer it (chat programs, KDE Connect).
- **Chat with a language model** (`alt+i`, `sora-shell toggle chat`): a server on this computer that speaks OpenAI's protocol (llama.cpp,
  Ollama, LM Studio) or OpenRouter. `[shell] chat_url`, `chat_model`, `chat_key_file`, in Settings > SHELL & AI. Nothing is kept on disk.
- **Several screens**: every screen has a workspace, a bar and a dock of its own; the pointer goes from one to the next and takes a
  dragged window along. Plugged in and out while running. `alt+n` goes to the next screen, `alt+shift+n` takes the window there
  (`focusoutput`, `movetooutput`, `sora-cli outputs`); places in Settings > DISPLAY & INPUT or `[[monitor]] x`.
- **Screen sharing** asks in a dialog of the shell which screen to share, if any; the installer sets xdg-desktop-portal-wlr up for that.
- **Fingerprint** on the lock screen, beside the password, if `pam_fprintd` is installed (`[lock] fingerprint`).
- **Dock** with pinned and running programs, always there or when the pointer touches the lower edge (`[shell.dock]`, Settings > BAR,
  `sora-shell dock`); the same icons as the bar module `tasks`.
- The bar tells when a program uses the microphone or a camera, or sees the screen; a click names it.
- **All keys at a glance** with `alt+/`; typing searches.
- **Another wallpaper by itself** every so many minutes: `[wallpaper] change_every`, in Settings > APPEARANCE.
- **Pinned windows**: `alt+p`, `sora-cli togglepin` or `pinned = true` in a `[[window_rule]]` keep a floating window on the screen on every workspace.
- `alt+b` or `sora-shell bar` hides the bar and shows it again.
- **Media**: with more than one player the top panel lets you choose; `sora-shell player` goes to the next.
- **Hibernate** in the session menu, where the computer can do it.
- **Networks**: a wrong Wi-Fi password is told and asked for again, saved networks and Bluetooth devices can be forgotten, hidden networks
  joined, and the VPNs of NetworkManager (also WireGuard) switched in the right panel.
- **Launcher**: open windows, what programs offer ("New private window"), sums, commands and a web search in one list;
  `?` searches the web at once, an address opens in the browser.
- **Clipboard history** shows pictures; Delete forgets an entry, `> wipe clipboard` all.
- **Suspend on an empty battery**, a minute after a warning, at 3 % (`[shell] battery_suspend`, 0 for never).
- **Overview** (`alt+o`, `sora-cli overview`): all workspaces with their windows, live. Drag a window to another workspace, click
  to go there, middle click to close; arrows, Tab, Enter, 1 to 9, with shift to take the window along.
- **Touchpad gestures**: three fingers sideways pull the next workspace in, up opens the overview, a pinch
  the launcher. Two-finger pinches and other swipes reach the programs (`pointer-gestures`).
- **Colours for other programs**: `sora-wallpaper apps on NAME`, or Settings > COLOURS & FONT, for GTK 3/4, Qt (qt5ct, qt6ct),
  kitty, foot, alacritty, ghostty and fuzzel. Open terminals change at once.
- **Notifications** are grouped by program, show when they came, and are kept over a restart for a week
  (`[shell] notification_history = false` turns that off).
- **First login**: a new user gets `sora-shell` instead of the demo bar and mako, and a welcome page with the first keys, the
  presets and what is not installed.
- **Default keys** for the launcher, panels, clipboard, screenshots, wallpaper, session menu, and all media
  keys, which also work on the lock screen. `does` names a bind in the settings.
- **Screenshots** in the shell: `sora-shell snip` freezes the screen; drag a region, click a window or press Enter
  for everything. Copies and saves, draws on it first, reads text (`tesseract`) or a QR code (`zbarimg`),
  records a video of the part, or copies a colour through a loupe.
- Recordings can have the sound of the system or the microphone; the bar shows how long one runs.
- **IPC**: `windows` lists all windows as JSON, `focuswindow ID` goes to one.
- **More switches in the right panel**: night light, power profile, stay awake, game mode, microphone, airplane
  mode; under the sliders the volume of every program and the choice of output and input.
- **Game mode**: `sora-cli gamemode on` switches off animations, blur, transparency and sleep until it is
  switched off again.
- **Password dialog**: `sora-shell` is a polkit agent, so programs can ask for administrator rights
  without another agent running.
- **Night light**: `[night_light]`, `sora-cli nightlight`, in the right panel and in the bar; by hand or by
  the time of day. Screenshots keep the true colours.
- **Idle**: `[idle]` locks, turns the screen off and suspends after a time without input; videos and
  `sora-cli awake on` hold it back. `sora-cli screen off`. The session is locked before every sleep.

## 0.3.0 (alpha), 2026-12-23

### Added

- **A complete shell**, `sora-shell`: bar, launcher (programs, calculator,
  clipboard, emoji, commands), notifications, on-screen display, session menu and
  three hidden panels that open at the screen edges: clock, calendar, media and
  weather at the top; system load, network traffic, busiest programs and AI on the left; Wi-Fi, Bluetooth, sliders and
  past notifications on the right. Everything moves softly and turns around in the
  middle of a movement without a jerk. An AI card shows a local model server, today's tokens of Claude Code and
  opencode, and the OpenRouter balance. Look and colours follow your windows and wallpaper. Needs Quickshell.
- **Window switcher** on alt+tab (`switchernext`, `switcherprev`): live thumbnails of the
  windows of all workspaces, last used first. A config with its own `[[bind]]` list needs
  both binds added.
- **Light and dark**: `[appearance] theme_mode = "light" | "dark" | "auto"` changes colours,
  wallpaper (`[wallpaper] light`, `dark`), GTK, Qt and browsers together, `auto` by the time
  of day. `[palette.light]` and `[palette.dark]` fix colours. `sora-shell toggle theme`.
- **Settings window**: `sora-shell toggle settings` changes presets, look, display, input, shell
  and key combinations; everything works at once and `config.toml` stays as it is.
- **Smoother opening of windows**: a new tile waits for its first picture at the right size, so kitty no
  longer flashes a small window, and the others move aside at that moment instead of leaving a hole.
  New curve `soft`.
- **ANIMATIONS in the settings**: style, curve, speed, size and side of every event, and a button to try.
- **A bar of your own**: `[shell.bar]` or BAR in the settings: any edge of the screen, four styles, icons,
  size, distance, clock format, and which modules are on it in which order. Also single colours, font,
  tiling, animations, and where notifications, volume and launcher appear. Presets carry all of it.
- The refresh rate and tap-to-click change without a new login; `sora-cli output` lists the rates.
- Windows of one fixed size float; a `[[window_rule]]` with `floating = false` tiles them.
- Programs can ask for all keys while focused (keyboard-shortcuts-inhibit), like virtual machines.
- **Presets**: `sora-cli preset list | apply NAME | save NAME | reset` change colours, wallpaper,
  corners, blur, gaps and font together. `clyde`, `gruvbox` and `ascii-cyber` are included, each
  light and dark. New generated files for btop and fastfetch.
- **overrides.toml** and `sora-config`: programs change settings there and never write
  `config.toml`. `sora-cli reload` reads the configuration at once and reports mistakes.
- **Touch screens**: several fingers, taps focus windows and close menus, and the lock
  screen works. Swipes from the edges open the hidden panels of `sora-shell`, a tap
  outside closes them. `[input.touch]` has `enabled` and `transform`.
- **Videos as wallpaper**: `sora-wallpaper` and `[wallpaper] default` take mp4, webm,
  mkv, mov and gif. Decoded by the graphics card where the driver has the codec, paused
  behind fullscreen windows.
- **Lyrics** in the top panel of `sora-shell`: the line being sung is lit up, a click
  jumps to a line. From a `.lrc` file beside the song, or from lrclib.net with
  `[shell] lyrics = true`.
- **`[[layer_rule]]`**: `animate = false` keeps sora's layer animations away from
  programs that move by themselves, chosen by `namespace`.
- **Dragging tiles**: `drag_modifier` + left button lifts a tile and tiles it
  again where it is dropped; with the right button its nearest borders move
  (`spiral`). Clicks with the modifier held no longer reach a tiled window.
- **Wallpaper picker**, `sora-wallpaper pick`: a carousel of thumbnails with
  search, framed like your windows; the desktop previews the picture in the middle
  together with its colours.
  The choice is restored at login; `random` and `set FILE` work from binds.
- **Colours from the wallpaper**: borders, demo bar, OSD and lock screen follow the
  picture, with include files for kitty, fuzzel and dunst. sora reads
  `theme.toml` next to `config.toml` and takes only colours from it.
- **Built-in lock screen**, `sora-lock`: clock, date, a visible password field,
  the active keyboard layout, wrong-password and Caps Lock messages, in seven
  languages. Elements, colours, font and background are set in `[lock]`.
  It is the default when `[lock] command` is not set; `command` still selects
  any other locker. Building now needs the PAM headers.

### Fixed

- A pointer pushed to the right or bottom edge of the screen stays on the bar or
  panel there.
- A second mouse button pressed during a drag no longer ends it, and clients no
  longer get button releases without a press. Only left and right buttons drag.
- Reloading the config no longer resets the tiling mode or keyboard layout chosen
  at runtime, unless that setting itself was edited.
- The lock screen starts in the first configured keyboard layout. Locking while
  e.g. a Cyrillic layout was active made the locker reject the right password.
  The previous layout returns on unlock.

## 0.2.0 (alpha), 2026-12-22

The first tagged release. sora can now be the session you log in to, not only a
window inside another compositor.

### Added

- **Native session** (`sora --drm`): DRM/KMS output, libinput, libseat, hardware
  mode selection, software cursor, virtual terminal switching.
- **Installer and login session**: `packaging/install.sh` builds and installs
  sora, registers it with login managers and creates a default config and bar.
- **Appearance**: rounded corners, active/inactive borders, shadows, opacity,
  Dual Kawase blur, inner and outer gaps.
- **Animations** for windows, layers, workspaces, borders and focus, each with
  its own style and spring or bezier curve (`[animations]`).
- **Layouts** `master` and `grid` next to `spiral`, per workspace.
- **Binds**: focus and swap by direction, keyboard resize, split toggle,
  pseudotiling, special workspace, scroll wheel, repeating and lock-screen
  binds, `nested_modifier`, `drag_modifier`.
- **Focus follows mouse**, on by default (`focus_follows_mouse = false` for
  click to focus).
- **XWayland** with shared clipboard and output scale.
- **Protocols**: screencopy, primary selection, data control, activation,
  fractional scale, viewporter, idle notify, cursor shape, linux-dmabuf,
  server-side decorations, popup grabs.
- **Config**: monitors, keyboard layouts, touchpad and mouse settings, window
  rules, autostart, locker command.
- **IPC**: `subscribe` event stream, `tags`, `layout`, `keyboard`, `lock`,
  `lockstatus`.
- On-screen display for volume, brightness, layout, power, network and media in
  the demo Quickshell shell.

### Changed

- The main loop is event driven (calloop) instead of polling every 2 ms.
- The output runs at the panel's or the parent monitor's real refresh rate.
- A native session can use tiled scanout buffers. Compositing into linear ones
  took about 9 ms per frame at 2880×1800 and missed every second vblank at 120 Hz.
- A crashed locker leaves the session locked. `ctrl+alt+l` or `sora-cli lock`
  starts it again.
- Fullscreen windows cover bars.

### Fixed

- Scrolling: input timestamps, `axis_stop` when fingers leave the touchpad, and
  pointer focus after the content under a resting pointer changes.
- Focus, minimize, maximize and floating geometry around bars and across
  workspaces.
- A client can no longer unlock a session that another client locked.
- `sora-cli subscribe` streams events instead of ending at once.

### Known gaps

- One output on one GPU; no hotplug.
- The native session has only been tested on one laptop.
- The wlcs conformance gate was last run on alpha 0.1.
- PipeWire screen sharing needs an external portal such as
  `xdg-desktop-portal-wlr`.

## 0.1 (alpha), 2026-12-20

First public version: a nested tiling compositor with spiral layout, workspaces,
floating windows, animations, layer shell, foreign toplevels, session lock, IPC
and a wlcs conformance gate. It was not tagged.
