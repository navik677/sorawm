# Lyrics, video wallpapers, window switcher, touch screens

Four independent parts, asked for together by the owner; built and committed one
by one in this order.

## Lyrics (`sora-shell`)

Below the media card of the top panel: a few lines, the one being sung lit up and
kept in the middle. A `.lrc` file next to a local song wins; otherwise LRCLIB is
asked, only with `[shell] lyrics = true` (it learns what you listen to) and only
while the panel is open. Without synchronised lyrics nothing is shown. A click on a
line jumps there.

## Video wallpapers (`sora-wallpaper`)

`sora-wallpaper set FILE` and `[wallpaper] default` take mp4, webm, mkv, mov and gif,
the picker lists them. The first seconds give a still picture for thumbnail, colours
and lock screen. It is drawn by an own background layer (Qt Multimedia, hardware
decoding where the driver has the codec), no mpvpaper or swww.

*Not in the compositor process*: a codec crash would end the session, and the core
stays free of it. Same single line in config.toml. It stops while a fullscreen window
hides it.

## Window switcher (compositor)

Actions `switcher_next` / `switcher_prev`, alt+tab in the examples: hold the modifier,
Tab walks through the windows of all workspaces, last used first; releasing the
modifier picks, Esc cancels, a click picks. Thumbnails are the live surfaces drawn
smaller, without copies: only the compositor has them. No text: the core has no
font rendering, and that is not worth one.

Alternative: a capture protocol and a switcher in the shell. More moving parts, a
copy per window and frame, and the release of a modifier is not visible to a client.

## Touch screens (compositor)

`wl_touch` for clients (several fingers), tap focuses like a click, popups and the
lock screen work, coordinates follow the output. The edge strips of the shell open
their panel when touched. No own gestures yet.

The development machine has no touch screen: checked with a real Wayland client in
the test harness only.
