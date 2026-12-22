# Configurable animations and high refresh rates

Approved by the owner on 2026-12-22.

**Intent.** Nearly everything that changes on screen should move, with a calm,
slightly springy character that suits the owner's "Clyde" rice, and it should
run at the panel's real refresh rate.

**Approaches.** (1) Extend the existing springs with styles, curves and more
events: chosen, it reuses the damage, snapshot and test machinery. (2) Custom
per-window shaders (burn, wobble): more spectacular, much harder to maintain.

**Design**

- `[animations]`: `enabled`, `speed`, `[animations.curves]` and one table per
  event: `window_open`, `window_close`, `window_move`, `minimize`, `restore`,
  `fullscreen`, `floating`, `special`, `layer_open`, `layer_close`,
  `workspace`, `border`, `pulse`, `dim`. Writing a table turns the event on.
- Window/layer styles: fade, zoom, popin, slide (with `side`), drop, squash,
  none. Workspace styles: slide, slidevert, fade, slidefade, zoom, stack, none.
- Curves: springs (stiffness, damping), presets, cubic beziers.
- Without the section sora animates what it did before.
- Only the picture moves; input and configures use the final geometry at once.
- Not animated: the lock screen (nothing may shine through) and
  background/bottom layers (they feed the cached blur backdrop).
- Refresh: DRM honours `width`/`height`/`refresh` of `[[monitor]]` and
  otherwise takes the fastest mode at the preferred resolution; a nested sora
  follows the parent's monitor instead of assuming 60 Hz.

**Steps** (each validated and committed): refresh rate; animation core, config
and rendering; docs and the owner's config.
