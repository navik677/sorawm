# Wallpaper picker and wallpaper theme — design

**Intent.** Choose a wallpaper by looking at it, keep it across logins, and have
the colours of the whole desktop follow it.

## Behaviour

- A Quickshell panel above the bar: thumbnail carousel, live preview on the desktop,
  current picture marked, type to search, arrows, wheel or mouse, Enter/click applies, Ctrl+R random, Esc closes.
- `sora-wallpaper pick | set FILE | random | restore | list | current`.
- `[wallpaper]` in config.toml: `directory`, `default`, `theme`, `on_change`.
- The choice is restored at login; a missing file falls back to `default`.
- Theme targets: window borders, bar, OSD, picker, `sora-lock`, and include files
  for kitty, fuzzel and dunst. `colors.json` and `on_change` cover the rest.
- `sora-lock` shows the wallpaper unless `[lock] background` is set.

## How

- `crates/sora-wallpaper` computes the palette (OKLCH, always dark, readable
  contrast guaranteed) and writes `~/.config/sora/theme.toml` plus
  `~/.config/sora/theme/*`. swaybg keeps drawing the picture.
- sora overlays the colours in `theme.toml` on config.toml: appearance only, never
  commands or binds. The compositor knows nothing about wallpapers.
- A theme change must not reset the runtime layout mode or the keyboard layout.
- Only processes of the same Wayland session are signalled or replaced.

## Approaches

1. fuzzel list: no real previews.
2. Everything in QML (ColorQuantizer): random and restore would need a running
   shell, and the palette could not be unit-tested.
3. **Rust helper + small QML picker (picked).** Existing generators (matugen,
   pywal) would be one more dependency and know nothing about sora.

Non-goals: light themes, GTK/Qt application themes, animated wallpapers,
different pictures per output.
