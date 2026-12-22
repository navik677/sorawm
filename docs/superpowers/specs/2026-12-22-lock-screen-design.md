# Built-in lock screen — design

**Intent.** On lock the user must see where the password goes and which keyboard
layout is active, instead of typing blind. Parts of the screen can be turned
off, and any other locker can be used instead.

## Behaviour

- Centred: clock, date, password field (one dot per character), layout code
  next to it, a status line below (checking, wrong password, Caps Lock).
- Field and layout are always visible; the layout follows switching.
- Background: a picture (scaled to cover) or a colour. Colours are configurable.
- `[lock]` switches: `show_clock`, `show_date`, `show_input`, `show_layout`,
  `show_status`, all on by default. With everything off only the background is
  left and the password still works.
- Texts, weekday and month names are translated: en, uk, es, ja, de, fr, pl.
  `language` picks one; by default it follows the locale, else English.
- `command` set: that locker runs and none of the above applies.
  `command = ""` turns locking off, as before.

## Constraints

- Core only: a separate program, `sora-lock`, that speaks `ext-session-lock-v1`.
- A broken config, missing picture or unknown value never prevents locking or
  unlocking; defaults are used.
- Never lock when the password could not be checked (no PAM service).
- If it dies the session stays locked (existing compositor behaviour).
- The password is never logged and is wiped from memory after use.
- The owner's own config is not changed.

Non-goals: fingerprint UI, user pictures, media controls, animations.

## Approaches

1. swaylock with more flags: cheapest, but a ring instead of a field.
2. Quickshell: 0.3.1 violates the lock protocol, smithay disconnects it.
3. **Own small locker (picked)**: exactly the wanted look; costs a new crate,
   a PAM build dependency and a PAM service file.
