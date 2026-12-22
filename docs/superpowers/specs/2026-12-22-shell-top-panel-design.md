# sora-shell: top panel and smoother motion

**Intent.** Daily things one touch away without an overloaded left sidebar, and
motion that feels like one system, as in sora itself: a complete shell.

## Behaviour

- **Top panel** `top`: centred, about 860 px wide, slides down from the top edge.
  Clock, date and weather | calendar | media. They move out of the left sidebar,
  which keeps system load and AI. Without a city the weather block is hidden.
- It opens from the **middle third** of the top edge: a full-width strip would eat
  clicks on tabs, and popups appear in the top right corner. Same rules as the
  sidebars: a peek closes on leave, one opened on purpose stays until Esc or a
  click elsewhere. `edges = false` turns it off too.
- Date and time on the bar open it; CPU, MEM, battery and AI open the left one.
  `sora-shell toggle top` for binds.
- **Motion**: shared durations and curves. Panels start softly and settle slowly,
  about 450 ms in and 300 ms out, and turn around smoothly from where they are.
  Content follows the frame slightly later and fades in. Popups slide in and out
  and their neighbours move over. Lists unfold; hover and selection flow.
- Input is never delayed: search and sliders answer at once.

Non-goals: window overview, new settings, changes to the compositor.

## Approaches

1. **Move clock, calendar, media and weather to the top** (picked): nothing twice,
   the left sidebar gets room. Cost: things change places.
2. Window overview by workspace: new feature, left sidebar stays overloaded.

## Left to the builder

Exact curves, sizes on narrow screens, file split. Checked in the headless cage
with screenshots, never in the owner's session.
