# Parity with other complete desktops

What someone coming from [illogical-impulse](https://github.com/end-4/dots-hyprland) (**ii**),
[Caelestia](https://github.com/caelestia-dots/shell) (**cae**) or
[Noctalia](https://github.com/noctalia-dev/noctalia-shell) (**noc**) finds here. Written from the
source trees as of 2026-12-22 and from sora's own code, not from its docs. Only behaviour was
compared: ii and cae are GPL, so no code, QML or pictures come from them.

- **State**: `done`, `partial` (what is missing stands behind it), `missing`, `no` (decided against, with the reason).
- **Size**: S below 100 lines, M a few hundred, L a subsystem, XL several.
- **Priority**: 1 daily use, 2 noticed within a week, 3 extra.

A row changes its state in the commit that builds it. Order of work: priority, then size.

## Shell

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Bar: four sides, styles, modules by choice | yes | left only | yes | done | | |
| Bar: workspaces, title, clock, media, tray, load, network, battery | yes | yes | yes | done | | |
| Bar: privacy (microphone, camera or screen in use) | yes | no | yes | done | | |
| Bar: user-defined module (command) | no | no | yes | done | | |
| Bar: hide and show by key | yes | yes | yes | done: `alt+b` | | |
| Taskbar / dock with pinned programs | yes | no | yes | done: `[shell.dock]`, and `tasks` for the bar | | |
| Launcher: programs by use, calculator, clipboard, emoji, commands | yes | yes | yes | done | | |
| Launcher: open windows | no | no | yes | done | | |
| Launcher: web search, actions of the desktop entry, shell actions | yes | partly | yes | done | | |
| Overview of all workspaces with live windows, drag between them | yes | no | yes (window switcher) | done: `overview.rs` | | |
| Dashboard: load, traffic, processes | yes | yes | yes | done | | |
| Dashboard: GPU | no | yes | yes | done for amdgpu and Intel; NVIDIA has no file to read | | |
| Control center: Wi-Fi, Bluetooth, sliders, quiet, record, theme | yes | yes | yes | done | | |
| Control center: night light, keep awake, power profile, microphone, screenshot, colour picker, airplane, game mode | yes | yes | yes | done | | |
| Notifications: popups, actions, list, quiet, critical | yes | yes | yes | done | | |
| Notifications: grouped by program, time, history over a restart | yes | yes | yes | done | | |
| Notifications: inline reply | no | no | yes | done | | |
| OSD: volume, brightness, layout, Caps Lock | yes | yes | yes | done | | |
| Media: cover, seek, controls | yes | yes | yes | done | | |
| Media: choose between players | yes | yes | yes | done | | |
| Lyrics, synchronised | yes | yes | no | done | | |
| Audio visualiser | yes | yes | yes | done: through `cava`, only while the panel is open | | |
| Song recognition | yes | no | no | done: through `songrec`, tried only with a stand-in | | |
| Session menu: lock, suspend, log out, reboot, power off | yes | yes | yes | done | | |
| Clipboard history, text | yes | yes | yes | done | | |
| Clipboard history: pictures, delete, wipe | yes | yes | yes | done | | |
| Calendar | yes | yes | yes | done | | |
| Calendar: events (ics) | no | no | yes | done: read only; files, folders, https addresses | | |
| To-do list, timer, notes | yes | no | plugin | done: `alt+u` | | |
| Weather | yes | yes | yes | done | | |
| Tray with menus | yes | yes | yes | done | | |
| AI chat | yes | no | plugin | done: OpenAI's protocol, local or OpenRouter; no attachments or tools | | |
| Translator | yes | no | plugin | done: `translate-shell` or the chat's model | | |
| Cheat sheet of the keys | yes | no | no | done: `alt+/` | | |
| On-screen keyboard | yes | no | no | done: virtual-keyboard-v1, `wvkbd` as the keyboard; tried only with a stand-in | | |
| Desktop widgets (clock, weather, media) | yes | yes | yes | partial: clock, date and weather; no media, not movable | M | 3 |
| Screen corners, hot corners | yes | yes | yes | done as edges | | |
| Anime browser, periodic table, crosshair, FPS limiter | yes | no | no | no: not a part of a desktop | | |
| Plugins | no | no | yes | no: IPC, `sora-cli subscribe` and the custom module are the interface | | |
| Settings window | yes | yes | yes | done | | |
| First run: welcome, choice of a look, keys | yes | no | yes | done: `WelcomePage.qml` | | |

## Screen

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Screenshot of a region, window or the screen, on a frozen picture | yes | yes | yes | done: `Snip.qml` | | |
| Annotation | swappy | yes | yes | done: `Drawings.qml` | | |
| OCR | yes | no | no | done; needs `tesseract` | | |
| Picture search, QR codes | yes | no | no | done: QR codes with `zbarimg`; no picture search, it uploads the picture | | |
| Colour picker | yes | yes | yes | done: `Loupe.qml` | | |
| Recording: whole screen | yes | yes | plugin | done | | |
| Recording: region, sound | yes | yes | plugin | done | | |
| Night light, by hand and by time | yes | no | yes | done | | |
| Zoom | yes | no | no | done | | |
| Brightness of external displays (ddcutil) | yes | yes | yes | done: tried only with a stand-in | | |

## Look

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Wallpaper: picker, video, restore | yes | yes | yes | done | | |
| Wallpaper: random, change by time | yes | yes | yes | done | | |
| Colours from the wallpaper: borders, shell, lock, kitty, fuzzel, btop, dunst | yes | yes | yes | done | | |
| Colours for GTK 3/4 | yes | yes | yes | done: `sora-wallpaper apps on gtk`; programs that run keep the old ones | | |
| Colours for Qt 5/6 (KDE, qt6ct) | yes | yes | yes | done with qt5ct and qt6ct | | |
| Colours for foot, alacritty, ghostty and running terminals | yes | yes | yes | done | | |
| Light, dark, automatic | yes | yes | yes | done | | |
| Presets of a whole look | no | schemes | schemes | done | | |

## Session

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Lock screen: PAM, clock, layout | yes | yes | yes | done | | |
| Lock screen: fingerprint | yes | yes | yes | done; untested without an enrolled finger | | |
| Lock screen: media, notifications, weather | no | yes | yes | no for messages: they may be private; rest missing | M | 3 |
| Idle: lock, screen off, suspend | hypridle | yes | yes | done: `[idle]` | | |
| Lock before sleep, whoever asks for it | hypridle | yes | yes | done: `sora-sleep-lock` | | |
| Keep awake | yes | yes | yes | done | | |
| Battery warnings, suspend when empty | yes | yes | yes | done | | |
| Power profiles | yes | yes | yes | done | | |
| polkit agent | yes | no | yes | done: `AuthDialog.qml` | | |
| Keyring | gnome-keyring | dots | yes | no: gnome-keyring over PAM does it | | |

## Network and sound

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Wi-Fi: list, password, connect | yes | yes | yes | done | | |
| Wi-Fi: forget, wrong password told, hidden networks | partly | yes | yes | done | | |
| VPN | no | yes | yes | done: what NetworkManager has saved | | |
| Bluetooth: list, pair, connect, battery | yes | yes | yes | done | | |
| Bluetooth: forget | yes | yes | yes | done; untested without hardware | | |
| Sound: volume and microphone | yes | yes | yes | done | | |
| Sound: volume of each program, choice of device | yes | yes | yes | done: `Mixer.qml` | | |

## Compositor

| Feature | ii (Hyprland) | cae (Hyprland) | noc (any) | sora | Size | Prio |
|---|---|---|---|---|---|---|
| Tiling, floating, scratchpad, rules, animations, blur | yes | yes | n/a | done | | |
| Several monitors, hotplug | yes | yes | yes | done; the DRM side is untested on real displays | | |
| Touchpad: swipe between workspaces, pinch for programs | yes | yes | n/a | done: `gestures.rs`; untested on a real touchpad | | |
| Gamma control protocol (wlsunset, gammastep) | yes | yes | n/a | no: only wanted by programs for a night light, which is built in | | |
| Global media keys without a config | yes | yes | n/a | done | | |
| Pin a floating window | yes | yes | n/a | done: `alt+p` | | |
| Screen sharing (portal) | yes | yes | n/a | done: xdg-desktop-portal-wlr, with a dialog of the shell | | |
| ext-image-copy-capture | yes | yes | n/a | not now: grim, wf-recorder and the wlr portal use zwlr-screencopy | | |
| ext-workspace | yes | yes | used | not now: IPC and `sora-cli subscribe` tell more | | |

## Install

| Feature | ii | cae | noc | sora | Size | Prio |
|---|---|---|---|---|---|---|
| One command, uninstall | yes | dots | packages | done | | |
| Tells what is missing | yes | no | no | done; the list grows with every feature | | |
| Packages (AUR, COPR, Nix) | no | yes | yes | no: needs accounts of the owner; `packaging/install.sh` stays the way | | |
