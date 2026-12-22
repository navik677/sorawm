//! Window-management actions behind keybinds that go beyond simple cycling:
//! directional focus/swap, keyboard resize, pseudotiling, relative workspace
//! switching and the special workspace.

use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::{
    drag::{DragGrab, DragKind},
    layout::{Direction, WindowId, neighbour},
    state::Sora,
};

impl Sora {
    /// Nearest visible window next to the focused one.
    fn neighbour_of_focused(&self, direction: Direction) -> Option<(WindowId, WindowId)> {
        let focused = self.focused_window()?;
        let rects: Vec<_> = self
            .focus_order(self.active_workspace)
            .into_iter()
            .filter_map(|id| self.windows.iter().find(|entry| entry.id == id))
            .map(|entry| (entry.id, entry.rect))
            .collect();
        Some((focused, neighbour(&rects, focused, direction)?))
    }

    pub fn focus_direction(&mut self, direction: Direction) {
        let target = match self.neighbour_of_focused(direction) {
            Some((_, id)) => id,
            // Nothing focused yet: any window will do.
            None if self.focused_window().is_none() => {
                match self.focus_order(self.active_workspace).first() {
                    Some(id) => *id,
                    None => return,
                }
            }
            None => return,
        };
        if let Some(index) = self.windows.iter().position(|entry| entry.id == target) {
            let serial = self.next_serial();
            self.focus_window(index, serial);
        }
    }

    /// Exchanges two tiles; floating windows are not part of the tree.
    pub fn swap_direction(&mut self, direction: Direction) {
        let Some((focused, target)) = self.neighbour_of_focused(direction) else {
            return;
        };
        if self.layouts[self.active_workspace].swap(focused, target) {
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Resizes the focused window by logical pixels: floating windows grow
    /// to the right/bottom, tiles move the split border next to them.
    pub fn resize_focused(&mut self, dx: i32, dy: i32) {
        let zone = self.tiling_zone();
        let Some(id) = self.focused_window() else {
            return;
        };
        let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) else {
            return;
        };
        if entry.fullscreen || (entry.floating && entry.maximized) {
            return;
        }
        if entry.floating {
            let grab = DragGrab {
                window: id,
                kind: DragKind::Resize,
                button: 0,
                edges: [false, true, false, true],
                start_pointer: Point::from((0.0, 0.0)),
                offset: Point::from((0.0, 0.0)),
                start: entry.rect,
            };
            self.apply_drag(&grab, Point::from((dx as f64, dy as f64)));
            return;
        }
        if let Some(size) = &mut entry.pseudo {
            // Start from what is on screen, not from a size clipped by the tile.
            size.w = (entry.rect.size.w + dx).max(50);
            size.h = (entry.rect.size.h + dy).max(50);
        } else {
            self.layouts[self.active_workspace].resize(id, dx, dy, zone.size);
        }
        self.layout_dirty = true;
        self.full_damage = true;
    }

    /// Flips the split holding the focused tile (side by side / stacked).
    pub fn toggle_split(&mut self) {
        if let Some(id) = self.focused_window()
            && self.layouts[self.active_workspace].toggle_split(id)
        {
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Pseudotiling: the window keeps its tile but only fills its middle.
    pub fn toggle_pseudo(&mut self) {
        let Some(id) = self.focused_window() else {
            return;
        };
        if let Some(entry) = self
            .windows
            .iter_mut()
            .find(|entry| entry.id == id && !entry.floating)
        {
            let tile = entry.rect.size;
            entry.pseudo = match entry.pseudo {
                Some(_) => None,
                None => Some(Size::from((tile.w * 2 / 3, tile.h * 2 / 3))),
            };
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Next/previous workspace among the occupied ones, wrapping around.
    pub fn switch_workspace_relative(&mut self, delta: i32) {
        let mut tags = self.occupied_tags();
        if let Err(at) = tags.binary_search(&self.active_workspace) {
            tags.insert(at, self.active_workspace);
        }
        let at = tags
            .iter()
            .position(|tag| *tag == self.active_workspace)
            .unwrap_or(0) as i32;
        let next = tags[(at + delta).rem_euclid(tags.len() as i32) as usize];
        let serial = self.next_serial();
        self.switch_workspace(next, serial);
    }

    /// Special windows float above the active workspace while shown and are
    /// minimized while hidden.
    fn special_ids(&self, shown_only: bool) -> Vec<WindowId> {
        self.windows
            .iter()
            .filter(|entry| entry.special.is_some())
            .filter(|entry| {
                !shown_only || (!entry.minimized && entry.workspace == self.active_workspace)
            })
            .map(|entry| entry.id)
            .collect()
    }

    fn set_minimized(&mut self, id: WindowId, minimized: bool) {
        if let Some(mut states) = self.states_of(id) {
            states.minimized = minimized;
            self.set_window_states(id, states);
        }
    }

    pub fn toggle_special(&mut self) {
        let shown = self.special_ids(true);
        if shown.is_empty() {
            self.show_special();
            return;
        }
        for id in shown {
            self.set_minimized(id, true);
        }
        // Back to the window that was focused before.
        if let Some(id) = self.special_return.take()
            && self.focus_order(self.active_workspace).contains(&id)
            && let Some(index) = self.windows.iter().position(|entry| entry.id == id)
        {
            let serial = self.next_serial();
            self.focus_window(index, serial);
        }
    }

    fn show_special(&mut self) {
        let ids = self.special_ids(false);
        let Some(&top) = ids.last() else {
            return;
        };
        if self.special_ids(true).is_empty() {
            self.special_return = self.focused_window().filter(|id| !ids.contains(id));
        }
        // Columns inside a slightly inset workarea.
        let zone = self.tiling_zone();
        let (mx, my) = (zone.size.w / 16, zone.size.h / 16);
        let gap = self.config.gaps().0;
        let count = ids.len() as i32;
        let step = (zone.size.w - 2 * mx + gap) / count;
        let mut order = ids.clone();
        order.sort_unstable();
        for (column, id) in order.into_iter().enumerate() {
            let workspace = self.active_workspace;
            if let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) {
                let old = (!entry.minimized).then_some(entry.rect);
                entry.workspace = workspace;
                entry.restore_rect = None;
                entry.rect = Rectangle::<i32, Logical>::new(
                    Point::from((zone.loc.x + mx + step * column as i32, zone.loc.y + my)),
                    Size::from(((step - gap).max(1), (zone.size.h - 2 * my).max(1))),
                );
                entry.loc = entry.rect.loc;
                if let Some(old) = old {
                    entry.fx.next_motion = Some(crate::anim::MotionKind::Floating);
                    entry.animate_from(old, &self.config.animations);
                }
            }
            self.set_minimized(id, false);
        }
        self.layout_dirty = true;
        self.full_damage = true;
        // Raise all of them, the most recently used one last.
        for id in ids {
            if let Some(index) = self.windows.iter().position(|entry| entry.id == id) {
                let entry = self.windows.remove(index);
                self.windows.push(entry);
            }
        }
        if let Some(index) = self.windows.iter().position(|entry| entry.id == top) {
            let serial = self.next_serial();
            self.focus_window(index, serial);
        }
    }

    /// Sends the focused window to the special workspace and shows it.
    pub fn move_focused_to_special(&mut self) {
        let Some(id) = self.focused_window() else {
            return;
        };
        let Some(mut states) = self.states_of(id) else {
            return;
        };
        if states.fullscreen || states.maximized {
            states.fullscreen = false;
            states.maximized = false;
            self.set_window_states(id, states);
        }
        let workspace = self.active_workspace;
        let Some(entry) = self
            .windows
            .iter_mut()
            .find(|entry| entry.id == id && entry.special.is_none())
        else {
            return;
        };
        entry.special = Some(entry.floating);
        entry.floating = true;
        self.layouts[workspace].remove(id);
        self.show_special();
    }

    /// Turns a special window back into a regular one on its workspace.
    pub(crate) fn release_special(&mut self, id: WindowId) {
        let Some(index) = self.windows.iter().position(|entry| entry.id == id) else {
            return;
        };
        let Some(was_floating) = self.windows[index].special.take() else {
            return;
        };
        if !was_floating {
            let workspace = self.windows[index].workspace;
            self.windows[index].floating = false;
            let focus = self.layouts[workspace].focus();
            let orientation = self.insert_orientation(workspace);
            self.layouts[workspace].insert(id, focus, orientation);
        }
        self.layout_dirty = true;
        self.full_damage = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    fn rect_of(server: &TestServer, id: WindowId) -> Rectangle<i32, Logical> {
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        entry.rect
    }

    fn two_tiles() -> (TestServer, WindowId, WindowId) {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let zone = server.state.tiling_zone();
        server.state.apply_layout(zone);
        let ids: Vec<_> = server.state.windows.iter().map(|e| e.id).collect();
        (server, ids[0], ids[1])
    }

    fn relayout(server: &mut TestServer) {
        let zone = server.state.tiling_zone();
        server.state.apply_layout(zone);
    }

    #[test]
    fn directional_focus_swap_and_resize_work_on_tiles() {
        let (mut server, a, b) = two_tiles();
        assert_eq!(server.state.focused, Some(b));
        server.state.focus_direction(Direction::Right);
        assert_eq!(server.state.focused, Some(b), "nothing further right");
        server.state.focus_direction(Direction::Left);
        assert_eq!(server.state.focused, Some(a));

        let before = rect_of(&server, a);
        server.state.resize_focused(40, 0);
        relayout(&mut server);
        assert_eq!(rect_of(&server, a).size.w, before.size.w + 40);

        server.state.swap_direction(Direction::Right);
        relayout(&mut server);
        assert!(rect_of(&server, a).loc.x > rect_of(&server, b).loc.x);
    }

    #[test]
    fn pseudo_window_is_centered_in_its_tile() {
        let (mut server, _, b) = two_tiles();
        let tile = rect_of(&server, b);
        server.state.toggle_pseudo();
        relayout(&mut server);
        let pseudo = rect_of(&server, b);
        assert_eq!(pseudo.size.w, tile.size.w * 2 / 3);
        assert!(tile.contains_rect(pseudo) && pseudo.loc.x > tile.loc.x);
        server.state.toggle_pseudo();
        relayout(&mut server);
        assert_eq!(rect_of(&server, b), tile);
    }

    #[test]
    fn special_workspace_hides_shows_and_releases_windows() {
        let (mut server, a, b) = two_tiles();
        let full = server.state.tiling_zone();
        server.state.move_focused_to_special();
        relayout(&mut server);
        assert_eq!(server.state.focused, Some(b), "shown after the move");
        assert_eq!(rect_of(&server, a), full, "its tile is freed");

        server.state.toggle_special();
        assert_eq!(server.state.focused, Some(a));
        assert_eq!(server.state.focus_order(0), vec![a]);

        // It follows to whichever workspace it is toggled on.
        let serial = server.state.next_serial();
        server.state.switch_workspace(2, serial);
        server.state.toggle_special();
        assert_eq!(server.state.focused, Some(b));
        assert_eq!(server.state.focus_order(2), vec![b]);

        // Moving it to a regular workspace tiles it again.
        server.state.move_focused_to_workspace(0);
        let entry = server.state.windows.iter().find(|e| e.id == b).unwrap();
        assert!(!entry.floating && entry.special.is_none());
        assert!(server.state.layouts[0].contains(b));
        assert!(!server.state.layouts[2].contains(b));
    }

    #[test]
    fn relative_switch_visits_occupied_workspaces_only() {
        let (mut server, _, _) = two_tiles();
        server.state.set_workspace_count(6);
        server.state.move_focused_to_workspace(3);
        server.state.switch_workspace_relative(1);
        assert_eq!(server.state.active_workspace, 3);
        server.state.switch_workspace_relative(1);
        assert_eq!(server.state.active_workspace, 0);
        server.state.switch_workspace_relative(-1);
        assert_eq!(server.state.active_workspace, 3);
    }
}
