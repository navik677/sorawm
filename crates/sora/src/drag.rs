//! Moving and resizing windows with the pointer (`drag_modifier` + button).
//!
//! A tile is lifted out of the layout once the pointer really moves and is
//! tiled again where it is dropped. In between it is a floating window, so
//! the rest of the compositor needs no special case for it.

use smithay::{
    desktop::layer_map_for_output,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    layout::{Direction, WindowId},
    state::{Sora, WindowStates, usable_zone},
};

/// Pointer travel that turns a click on a tile into a drag.
const LIFT_DISTANCE: f64 = 8.0;
/// Size of a lifted tile relative to the tile it had.
const LIFTED_SCALE: f64 = 0.75;
/// Smallest size a window can be resized to.
const MIN: i32 = 50;

/// Which edges a resize grab affects: top, bottom, left, right.
pub type DragEdges = [bool; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    /// Moves a floating window.
    Move,
    /// Resizes a floating window.
    Resize,
    /// A tile is held, but the pointer has not moved far enough to lift it.
    PressedTile,
    /// Moves a window taken out of the layout; it is tiled again on release.
    LiftedTile,
    /// Moves the split borders around a tile.
    TileEdges,
}

/// An active pointer grab on a window. While a grab is active pointer events
/// are compositor-only: clients see neither motion nor button events.
#[derive(Debug, Clone)]
pub struct DragGrab {
    pub window: WindowId,
    pub kind: DragKind,
    /// Button that ends the grab when released.
    pub button: u32,
    pub edges: DragEdges,
    /// Pointer position (logical) at grab start.
    pub start_pointer: Point<f64, Logical>,
    /// Pointer offset inside the window at grab start (move mode).
    pub offset: Point<f64, Logical>,
    /// Window rect at grab start (resize mode); the tile for `TileEdges`.
    pub start: Rectangle<i32, Logical>,
}

impl Sora {
    /// Begins a pointer grab: `resize` false moves the window, true resizes
    /// it. Floating windows resize from the edges under the pointer
    /// (bottom-right when none are near), tiles move their nearest borders.
    pub fn start_drag(
        &mut self,
        window: WindowId,
        resize: bool,
        button: u32,
        pos: Point<f64, Logical>,
    ) {
        let Some(entry) = self.windows.iter().find(|entry| entry.id == window) else {
            return;
        };
        if entry.fullscreen || (entry.floating && entry.maximized) {
            return;
        }
        let floating = entry.floating;
        let rect = entry.rect;
        let mut grab = DragGrab {
            window,
            kind: match (floating, resize) {
                (true, false) => DragKind::Move,
                (true, true) => DragKind::Resize,
                (false, false) => DragKind::PressedTile,
                (false, true) => DragKind::TileEdges,
            },
            button,
            edges: [false; 4],
            start_pointer: pos,
            offset: pos - rect.loc.to_f64(),
            start: rect,
        };
        if grab.kind == DragKind::TileEdges {
            let Some((tile, edges)) = self.nearest_tile_edges(window, pos) else {
                return;
            };
            grab.start = tile;
            grab.edges = edges;
        } else {
            const EDGE: f64 = 6.0;
            let rect = rect.to_f64();
            grab.edges = [
                pos.y - rect.loc.y < EDGE,
                rect.loc.y + rect.size.h - pos.y < EDGE,
                pos.x - rect.loc.x < EDGE,
                rect.loc.x + rect.size.w - pos.x < EDGE,
            ];
            if resize && !grab.edges.contains(&true) {
                // Right-click away from an edge: resize from the bottom-right.
                grab.edges[1] = true;
                grab.edges[3] = true;
            }
        }
        self.drag = Some(grab);
    }

    /// Tile of `window` on the active workspace.
    fn tile_rect(&self, window: WindowId) -> Option<Rectangle<i32, Logical>> {
        let mut tile = None;
        self.layouts[self.active_workspace].for_each_window(self.tiling_zone(), |id, rect| {
            if id == window {
                tile = Some(rect);
            }
        });
        tile
    }

    /// The tile of `window` and its movable borders nearest to `pos`, at most
    /// one per axis. None when the layout has no adjustable borders.
    fn nearest_tile_edges(
        &mut self,
        window: WindowId,
        pos: Point<f64, Logical>,
    ) -> Option<(Rectangle<i32, Logical>, DragEdges)> {
        let tile = self.tile_rect(window)?;
        let area = self.tiling_zone().size;
        let layout = &mut self.layouts[self.active_workspace];
        if layout.mode() != crate::layout::LayoutMode::Spiral {
            return None;
        }
        // Moving a border by nothing tells whether it exists.
        let mut movable = |side| layout.move_edge(window, side, 0, area);
        let (top, bottom) = (movable(Direction::Up), movable(Direction::Down));
        let (left, right) = (movable(Direction::Left), movable(Direction::Right));
        let upper = pos.y < tile.loc.y as f64 + tile.size.h as f64 / 2.0;
        let lefter = pos.x < tile.loc.x as f64 + tile.size.w as f64 / 2.0;
        let edges = [
            top && (upper || !bottom),
            bottom && !(upper && top),
            left && (lefter || !right),
            right && !(lefter && left),
        ];
        Some((tile, edges))
    }

    /// Takes the pressed tile out of the layout and attaches it to the pointer.
    fn lift_tile(&mut self, grab: &DragGrab) {
        let Some(entry) = self.windows.iter().find(|entry| entry.id == grab.window) else {
            return;
        };
        if entry.maximized {
            // Has no effect on a tile, but would make the lifted window huge.
            let states = WindowStates {
                maximized: false,
                fullscreen: entry.fullscreen,
                minimized: entry.minimized,
            };
            self.set_window_states(grab.window, states);
        }
        let Some(entry) = self
            .windows
            .iter_mut()
            .find(|entry| entry.id == grab.window)
        else {
            return;
        };
        self.layouts[entry.workspace].remove(entry.id);
        let old = entry.rect.to_f64();
        let scaled = |span: f64| (span * LIFTED_SCALE).max(MIN as f64).min(span).round();
        let size = Size::<f64, Logical>::from((scaled(old.size.w), scaled(old.size.h)));
        // Keep the grabbed spot of the window under the pointer.
        let at = |offset: f64, from: f64, to: f64| (offset / from.max(1.0)).clamp(0.0, 1.0) * to;
        let offset = Point::from((
            at(grab.offset.x, old.size.w, size.w),
            at(grab.offset.y, old.size.h, size.h),
        ));
        entry.floating = true;
        entry.restore_rect = None;
        entry.fx.next_motion = None;
        entry.rect.size = size.to_i32_round();
        // The next layout pass configures the client and closes the gap.
        self.layout_dirty = true;
        self.drag = Some(DragGrab {
            kind: DragKind::LiftedTile,
            offset,
            ..grab.clone()
        });
    }

    /// Ends the active grab; a lifted tile goes back into the layout, next to
    /// the tile under the pointer.
    pub fn end_drag(&mut self) {
        let Some(grab) = self.drag.take() else {
            return;
        };
        if grab.kind != DragKind::LiftedTile {
            return;
        }
        let Some(entry) = self
            .windows
            .iter_mut()
            .find(|entry| entry.id == grab.window && entry.floating)
        else {
            return;
        };
        if let Some(was_floating) = &mut entry.special {
            // Sent to the special workspace meanwhile: tile it on its return.
            *was_floating = false;
            return;
        }
        entry.floating = false;
        entry.restore_rect = None;
        entry.dirty = true;
        let workspace = entry.workspace;
        // Minimized and utility windows hold no tile.
        let tiled = !entry.minimized && !entry.utility;
        if tiled {
            let target = (workspace == self.active_workspace)
                .then(|| self.layouts[workspace].drop_target(self.tiling_zone(), self.pointer_pos))
                .flatten();
            let inserted = target.is_some_and(|(target, side)| {
                self.layouts[workspace].insert_beside(grab.window, target, side)
            });
            if !inserted {
                let focus = self.layouts[workspace].focus();
                let orientation = self.insert_orientation(workspace);
                self.layouts[workspace].insert(grab.window, focus, orientation);
            }
        }
        self.layout_dirty = true;
        self.full_damage = true;
    }

    /// Moves the grabbed split borders so that they follow the pointer.
    fn drag_tile_edges(&mut self, grab: &DragGrab, pos: Point<f64, Logical>) {
        let area = self.tiling_zone().size;
        let delta = (pos - grab.start_pointer).to_i32_round::<i32>();
        let sides = [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ];
        let edge = |rect: Rectangle<i32, Logical>, side| match side {
            Direction::Up => rect.loc.y,
            Direction::Down => rect.loc.y + rect.size.h,
            Direction::Left => rect.loc.x,
            Direction::Right => rect.loc.x + rect.size.w,
        };
        for (side, _) in sides.into_iter().zip(grab.edges).filter(|(_, held)| *held) {
            let Some(tile) = self.tile_rect(grab.window) else {
                self.drag = None;
                return;
            };
            let travel = match side {
                Direction::Up | Direction::Down => delta.y,
                Direction::Left | Direction::Right => delta.x,
            };
            // Relative to where the border is now: it stops at its limits
            // while the pointer moves on.
            let step = edge(grab.start, side) + travel - edge(tile, side);
            if step != 0 {
                self.layouts[self.active_workspace].move_edge(grab.window, side, step, area);
                self.layout_dirty = true;
                self.full_damage = true;
            }
        }
    }

    /// Applies an active grab to the window geometry. Move updates only the
    /// position (the client keeps its buffer); resize also reconfigures the
    /// client with the new size.
    pub fn apply_drag(&mut self, grab: &DragGrab, pos: Point<f64, Logical>) {
        let zone = usable_zone(&layer_map_for_output(&self.output));
        let Some(entry) = self
            .windows
            .iter_mut()
            .find(|entry| entry.id == grab.window)
        else {
            self.drag = None;
            return;
        };
        let tile = matches!(grab.kind, DragKind::PressedTile | DragKind::TileEdges);
        // A keybind or the client changed the window under the pointer.
        if entry.fullscreen || entry.floating == tile || (entry.floating && entry.maximized) {
            self.end_drag();
            return;
        }
        match grab.kind {
            DragKind::PressedTile => {
                let moved = pos - grab.start_pointer;
                if moved.x.hypot(moved.y) >= LIFT_DISTANCE {
                    self.lift_tile(grab);
                    if let Some(lifted) = self.drag.clone() {
                        self.apply_drag(&lifted, pos);
                    }
                }
                return;
            }
            DragKind::TileEdges => {
                self.drag_tile_edges(grab, pos);
                return;
            }
            DragKind::Move | DragKind::Resize | DragKind::LiftedTile => {}
        }
        if grab.kind == DragKind::Resize {
            let dx = (pos.x - grab.start_pointer.x).round() as i32;
            let dy = (pos.y - grab.start_pointer.y).round() as i32;
            let mut loc = grab.start.loc;
            let mut size = grab.start.size;
            if grab.edges[2] {
                // Shrink down to MIN (tiny windows only grow), grow up
                // to the workarea edge.
                let shift = dx
                    .max((zone.loc.x - grab.start.loc.x).min(0))
                    .min(grab.start.size.w - MIN);
                loc.x += shift;
                size.w -= shift;
            }
            if grab.edges[3] {
                size.w = (grab.start.size.w + dx).max(MIN);
            }
            if grab.edges[0] {
                let shift = dy
                    .max((zone.loc.y - grab.start.loc.y).min(0))
                    .min(grab.start.size.h - MIN);
                loc.y += shift;
                size.h -= shift;
            }
            if grab.edges[1] {
                size.h = (grab.start.size.h + dy).max(MIN);
            }
            // Keep the resized window inside the usable workarea (never
            // behind bars/docks or off-screen).
            let max_w = zone.size.w.max(1);
            let max_h = zone.size.h.max(1);
            size.w = size.w.max(MIN.min(max_w)).min(max_w);
            size.h = size.h.max(MIN.min(max_h)).min(max_h);
            let max_x = zone.loc.x + (zone.size.w - size.w).max(0);
            let max_y = zone.loc.y + (zone.size.h - size.h).max(0);
            loc.x = loc.x.clamp(zone.loc.x, max_x.max(zone.loc.x));
            loc.y = loc.y.clamp(zone.loc.y, max_y.max(zone.loc.y));
            entry.loc = loc;
            entry.rect = Rectangle::new(loc, size);
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                });
                toplevel.send_configure();
            }
        } else {
            let mut loc = Point::from((
                (pos.x - grab.offset.x).round() as i32,
                (pos.y - grab.offset.y).round() as i32,
            ));
            let max_x = zone.loc.x + (zone.size.w - entry.rect.size.w).max(0);
            let max_y = zone.loc.y + (zone.size.h - entry.rect.size.h).max(0);
            loc.x = loc.x.clamp(zone.loc.x, max_x.max(zone.loc.x));
            loc.y = loc.y.clamp(zone.loc.y, max_y.max(zone.loc.y));
            entry.loc = loc;
            entry.rect = Rectangle::new(loc, entry.rect.size);
        }
        // X11 clients place menus and scale input from their own idea of the
        // geometry, so they need to hear about moves too.
        if let Some(x11) = entry.window.x11_surface() {
            let _ = x11.configure(Some(entry.rect));
        }
        entry.dirty = true;
        self.full_damage = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{input, layout::LayoutMode, test_support::TestServer};
    use smithay::backend::input::{ButtonState, MouseButton};

    const LEFT: u32 = 0x110;
    const RIGHT: u32 = 0x111;

    fn area() -> Rectangle<i32, Logical> {
        Rectangle::from_size(Size::from((1000, 800)))
    }

    fn rect_of(server: &TestServer, id: WindowId) -> Rectangle<i32, Logical> {
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        entry.rect
    }

    fn relayout(server: &mut TestServer) {
        let zone = server.state.tiling_zone();
        server.state.apply_layout(zone);
    }

    /// Two drawn tiles side by side, `drag_modifier` held.
    fn two_tiles() -> (TestServer, WindowId, WindowId) {
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 1000, 800);
        server.toplevel_buffered("B", "app-b", 1000, 800);
        relayout(&mut server);
        let modifier = server.state.config.input.mouse.drag_modifier;
        server.state.held_mods = crate::config::mods_mask(&[modifier]);
        let id = |title: &str| {
            let entry = server.state.windows.iter().find(|e| e.title == title);
            entry.unwrap().id
        };
        let (a, b) = (id("A"), id("B"));
        (server, a, b)
    }

    fn motion(server: &mut TestServer, x: f64, y: f64) {
        let pointer = server.state.seat.get_pointer().unwrap();
        input::pointer_motion(&mut server.state, &pointer, Point::from((x, y)), 0);
    }

    fn button(server: &mut TestServer, code: u32, state: ButtonState) {
        let pointer = server.state.seat.get_pointer().unwrap();
        let name = match code {
            LEFT => MouseButton::Left,
            _ => MouseButton::Right,
        };
        input::pointer_button(&mut server.state, &pointer, Some(name), code, state, 0);
    }

    fn center(rect: Rectangle<i32, Logical>) -> (f64, f64) {
        (
            rect.loc.x as f64 + rect.size.w as f64 / 2.0,
            rect.loc.y as f64 + rect.size.h as f64 / 2.0,
        )
    }

    /// Presses the left button on `id` and moves far enough to lift it.
    fn lift(server: &mut TestServer, id: WindowId) {
        let (x, y) = center(rect_of(server, id));
        motion(server, x, y);
        button(server, LEFT, ButtonState::Pressed);
        motion(server, x + 30.0, y);
        relayout(server);
    }

    #[test]
    fn tile_is_lifted_and_tiled_again_where_it_is_dropped() {
        let (mut server, a, b) = two_tiles();
        let zone = server.state.tiling_zone();
        let before = rect_of(&server, b);
        let (x, y) = center(before);
        motion(&mut server, x, y);
        button(&mut server, LEFT, ButtonState::Pressed);
        motion(&mut server, x + 3.0, y);
        assert!(server.state.layouts[0].contains(b), "not lifted yet");

        motion(&mut server, x - 100.0, y);
        relayout(&mut server);
        assert!(!server.state.layouts[0].contains(b));
        let lifted = rect_of(&server, b);
        assert_eq!(lifted.size.w, (before.size.w as f64 * 0.75).round() as i32);
        assert!((center(lifted).0 - (x - 100.0)).abs() <= 1.0, "{lifted:?}");
        assert!(rect_of(&server, a).size.w > before.size.w, "gap closed");

        // Drop on the top half of the remaining tile.
        motion(&mut server, x - 100.0, zone.loc.y as f64 + 20.0);
        button(&mut server, LEFT, ButtonState::Released);
        relayout(&mut server);
        let (a, b) = (rect_of(&server, a), rect_of(&server, b));
        assert!(server.state.drag.is_none());
        assert!(server.state.windows.iter().all(|entry| !entry.floating));
        assert!(b.loc.y < a.loc.y && b.loc.x == a.loc.x, "{b:?} {a:?}");
    }

    #[test]
    fn click_with_the_modifier_leaves_the_tile_alone() {
        use crate::test_support::PointerEvent;
        let (mut server, a, b) = two_tiles();
        let before = (rect_of(&server, a), rect_of(&server, b));
        let (x, y) = center(before.0);
        motion(&mut server, x, y);
        server.pump_events();
        server.take_pointer_events();
        button(&mut server, LEFT, ButtonState::Pressed);
        button(&mut server, LEFT, ButtonState::Released);
        relayout(&mut server);
        assert_eq!((rect_of(&server, a), rect_of(&server, b)), before);
        assert_eq!(server.state.focused, Some(a));
        server.pump_events();
        let events = server.take_pointer_events();
        let buttons = events
            .iter()
            .filter(|event| matches!(event, PointerEvent::Button { .. }));
        assert_eq!(buttons.count(), 0, "{events:?}");
    }

    #[test]
    fn a_second_button_does_not_disturb_the_drag() {
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        button(&mut server, RIGHT, ButtonState::Pressed);
        button(&mut server, RIGHT, ButtonState::Released);
        let kind = server.state.drag.as_ref().map(|grab| grab.kind);
        assert_eq!(kind, Some(DragKind::LiftedTile));
        button(&mut server, LEFT, ButtonState::Released);
        assert!(server.state.layouts[0].contains(b));
        assert!(server.state.swallowed_buttons.is_empty());
    }

    #[test]
    fn lifted_window_is_never_lost() {
        // The last window has no tile to land next to.
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 1000, 800);
        relayout(&mut server);
        let modifier = server.state.config.input.mouse.drag_modifier;
        server.state.held_mods = crate::config::mods_mask(&[modifier]);
        let id = server.state.windows[0].id;
        let full = rect_of(&server, id);
        lift(&mut server, id);
        button(&mut server, LEFT, ButtonState::Released);
        relayout(&mut server);
        assert_eq!(rect_of(&server, id), full);

        // Fullscreen while lifted.
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        server.state.toggle_fullscreen();
        motion(&mut server, 500.0, 400.0);
        assert!(server.state.drag.is_none());
        assert!(server.state.layouts[0].contains(b));

        // Moved to another workspace while lifted.
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        server.state.move_focused_to_workspace(1);
        button(&mut server, LEFT, ButtonState::Released);
        assert!(server.state.layouts[1].contains(b));
        assert!(!server.state.layouts[0].contains(b));

        // Minimized while lifted: gets its tile when it is restored.
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        server.state.toggle_minimized();
        button(&mut server, LEFT, ButtonState::Released);
        assert!(!server.state.layouts[0].contains(b));
        let states = WindowStates::default();
        server.state.set_window_states(b, states);
        assert!(server.state.layouts[0].contains(b));

        // Closed while lifted.
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        server.destroy_last_toplevel();
        server.state.prune_dead();
        motion(&mut server, 500.0, 400.0);
        button(&mut server, LEFT, ButtonState::Released);
        assert!(server.state.drag.is_none());
        assert!(!server.state.layouts[0].contains(b));
    }

    #[test]
    fn toggle_floating_during_a_drag_tiles_the_window_once() {
        let (mut server, _, b) = two_tiles();
        lift(&mut server, b);
        let zone = server.state.tiling_zone();
        server.state.toggle_floating(zone);
        motion(&mut server, 100.0, 100.0);
        button(&mut server, LEFT, ButtonState::Released);
        assert_eq!(server.state.layouts[0].order().len(), 2);
        assert!(server.state.windows.iter().all(|entry| !entry.floating));
    }

    #[test]
    fn tile_flagged_maximized_can_be_lifted() {
        let (mut server, _, b) = two_tiles();
        server.state.toggle_maximized();
        let tile = rect_of(&server, b);
        lift(&mut server, b);
        let entry = server.state.windows.iter().find(|e| e.id == b).unwrap();
        assert!(entry.floating && !entry.maximized);
        assert!(entry.rect.size.w < tile.size.w);
    }

    #[test]
    fn floating_window_stays_floating_after_a_drag() {
        let (mut server, _, b) = two_tiles();
        let zone = server.state.tiling_zone();
        server.state.toggle_floating(zone);
        relayout(&mut server);
        lift(&mut server, b);
        button(&mut server, LEFT, ButtonState::Released);
        assert!(!server.state.layouts[0].contains(b));
    }

    #[test]
    fn right_drag_moves_the_nearest_tile_border() {
        let (mut server, a, b) = two_tiles();
        let (tile_a, tile_b) = (rect_of(&server, a), rect_of(&server, b));
        let (x, y) = center(tile_b);
        motion(&mut server, x + 50.0, y);
        button(&mut server, RIGHT, ButtonState::Pressed);
        // Far past the limit and back: the border is under the pointer again.
        for dx in [-20.0, -5000.0, -60.0] {
            motion(&mut server, x + 50.0 + dx, y + 40.0);
        }
        button(&mut server, RIGHT, ButtonState::Released);
        relayout(&mut server);
        let grown = rect_of(&server, b);
        assert!((grown.size.w - tile_b.size.w - 60).abs() <= 1, "{grown:?}");
        assert_eq!(grown.size.h, tile_b.size.h);
        assert!((rect_of(&server, a).size.w - tile_a.size.w + 60).abs() <= 1);

        // The grid has no borders to move; the click goes to the client.
        server.state.set_layout_mode(LayoutMode::Grid);
        relayout(&mut server);
        button(&mut server, RIGHT, ButtonState::Pressed);
        assert!(server.state.drag.is_none());
    }

    #[test]
    fn floating_drag_is_clamped_to_workarea() {
        let mut server = TestServer::new();
        server.layer(100, 100, false);
        server.toplevel("term", "foot");
        server.state.update_workarea();
        let zone = server.state.tiling_zone();
        server.state.toggle_floating(zone);
        let id = server.state.windows[0].id;
        let rect = server.state.windows[0].rect;
        // Try to drag the window far past the bottom-right corner.
        let inside = Point::from((rect.loc.x as f64 + 20.0, rect.loc.y as f64 + 20.0));
        server.state.start_drag(id, false, LEFT, inside);
        let grab = server.state.drag.clone().expect("drag started");
        server
            .state
            .apply_drag(&grab, Point::from((5000.0, 5000.0)));
        let moved = server.state.windows[0].rect;
        assert_eq!(
            moved.loc.x + moved.size.w,
            zone.loc.x + zone.size.w,
            "window stays inside right edge"
        );
        assert_eq!(
            moved.loc.y + moved.size.h,
            zone.loc.y + zone.size.h,
            "window stays inside bottom edge (above bars/docks)"
        );
        // And cannot be dragged above the top bar either.
        server.state.drag = None;
        server.state.start_drag(id, false, LEFT, inside);
        let grab = server.state.drag.clone().expect("drag started");
        server
            .state
            .apply_drag(&grab, Point::from((-5000.0, -5000.0)));
        let moved = server.state.windows[0].rect;
        assert_eq!(moved.loc.x, zone.loc.x);
        assert_eq!(moved.loc.y, zone.loc.y);
    }

    #[test]
    fn resizing_a_tiny_floating_window_does_not_panic() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.state.apply_layout(area());
        server.state.toggle_floating(area());
        let id = server.state.windows[0].id;
        let rect = Rectangle::new((300, 300).into(), (30, 20).into());
        server.state.windows[0].loc = rect.loc;
        server.state.windows[0].rect = rect;
        let start = Point::from((301.0, 301.0));
        server.state.start_drag(id, true, RIGHT, start);
        let grab = server.state.drag.clone().unwrap();
        for pos in [(290.0, 290.0), (320.0, 320.0), (-500.0, -500.0)] {
            server.state.apply_drag(&grab, Point::from(pos));
            let rect = server.state.windows[0].rect;
            assert!(rect.size.w >= 50 && rect.size.h >= 50, "{rect:?}");
            assert!(rect.loc.x >= 0 && rect.loc.y >= 0, "{rect:?}");
        }
    }
}
