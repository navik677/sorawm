# Dragging tiles with the mouse

**Goal:** with `drag_modifier` held, any window can be grabbed, tiles included,
so windows are rearranged without toggling them to floating first.

## Behaviour

- **Modifier + left on a tile:** after 8 px of movement the window is lifted: it
  leaves the layout, shrinks to 3/4 and follows the pointer above the others.
  The remaining tiles animate into the free space. A click without movement
  changes nothing, but is not passed to the client.
- **Release:** the window is tiled again next to the tile nearest to the pointer,
  on the side the pointer is on (left, right, top, bottom). `master` and `grid`
  have no sides: left/top means before that window, right/bottom after it.
- **Modifier + right on a tile:** moves the borders nearest to the pointer, one
  per axis (`spiral` only; the other layouts have fixed sizes).
- **Floating windows** behave as before and stay floating.
- Fullscreen and maximized floating windows cannot be grabbed. A tile that is
  merely flagged maximized looks like any other tile: lifting clears the flag.
- Only the left and right buttons drag.
- Whatever ends the drag (release, lock, fullscreen), a living window goes back
  into the layout. `togglefloating` during a drag tiles it at once.

## Approaches

1. **Lift, then insert at the drop position** (chosen): what Hyprland does; any
   arrangement can be reached with the mouse.
2. Swap two tiles on release: simpler, but the side cannot be chosen.
3. Lift and stay floating: rejected by the owner; retiling would need a key.

## Implementation

- `layout.rs` (pure, unit-tested): `drop_target`, `insert_beside`, `move_edge`.
- `state.rs`: `DragGrab::kind` tells the kinds of grab apart. A lifted tile is a
  floating window until `end_drag`, so everything else treats it as one.
- `input.rs`: releases are swallowed exactly for the presses that were.
