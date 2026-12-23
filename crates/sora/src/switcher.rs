//! The window switcher: thumbnails of all windows, last used first, for as
//! long as the modifier of its bind is held.

use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::{config, layout::WindowId, state::Sora, zwlr_toplevel::ZwlrToplevelHandler};

/// A quick press switches without a flash of the whole list.
const DELAY: f64 = 0.08;
const FADE: f64 = 0.12;
const GAP: f64 = 16.0;
const PADDING: f64 = 20.0;

const KEY_ESC: u32 = 1;
const KEY_ENTER: u32 = 28;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;

pub struct Switcher {
    pub windows: Vec<WindowId>,
    pub selected: usize,
    /// Releasing all of these picks the selected window.
    mods: u8,
    /// Seconds since it was opened.
    age: f64,
}

impl Switcher {
    /// 0 invisible, 1 completely there.
    pub fn visibility(&self) -> f64 {
        ((self.age - DELAY) / FADE).clamp(0.0, 1.0)
    }
}

/// The panel and one cell per window.
pub type Cells = (Rectangle<f64, Logical>, Vec<Rectangle<f64, Logical>>);

/// Puts the cells in rows in the middle of the output.
pub fn arrange(
    sizes: &[Size<i32, Logical>],
    output: Size<i32, Logical>,
) -> (Rectangle<f64, Logical>, Vec<Rectangle<f64, Logical>>) {
    let (width, height) = (output.w as f64, output.h as f64);
    let room = width * 0.9 - PADDING * 2.0;
    let mut cell_height = (height * 0.2).clamp(40.0, 260.0);
    let rows = loop {
        let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
        for size in sizes {
            let aspect = size.w.max(1) as f64 / size.h.max(1) as f64;
            let cell = (cell_height * aspect.clamp(0.6, 2.4)).min(room);
            match rows.last_mut() {
                Some((used, cells)) if *used + GAP + cell <= room => {
                    *used += GAP + cell;
                    cells.push(cell);
                }
                _ => rows.push((cell, vec![cell])),
            }
        }
        let needed = rows.len() as f64 * (cell_height + GAP) - GAP + PADDING * 2.0;
        if needed <= height * 0.9 || cell_height < 24.0 {
            break rows;
        }
        cell_height *= 0.9;
    };
    let widest = rows.iter().map(|(used, _)| *used).fold(0.0, f64::max);
    let size = Size::from((
        widest + PADDING * 2.0,
        rows.len() as f64 * (cell_height + GAP) - GAP + PADDING * 2.0,
    ));
    let panel = Rectangle::new(
        Point::from(((width - size.w) / 2.0, (height - size.h) / 2.0)),
        size,
    );
    let mut cells = Vec::with_capacity(sizes.len());
    let mut y = panel.loc.y + PADDING;
    for (used, row) in rows {
        let mut x = (width - used) / 2.0;
        for cell in row {
            cells.push(Rectangle::new(
                Point::from((x, y)),
                Size::from((cell, cell_height)),
            ));
            x += cell + GAP;
        }
        y += cell_height + GAP;
    }
    (panel, cells)
}

impl Sora {
    /// All windows a user can switch to, last used first.
    fn switchable(&self) -> Vec<WindowId> {
        let usable = |id: WindowId| {
            self.windows
                .iter()
                .any(|entry| entry.id == id && !entry.utility && !entry.override_redirect)
        };
        let recent = self.focus_history.iter().rev().copied();
        // Then the ones that never had the focus, topmost first.
        let rest = self.windows.iter().rev().map(|entry| entry.id);
        let mut order = Vec::new();
        for id in recent.chain(rest) {
            if usable(id) && !order.contains(&id) {
                order.push(id);
            }
        }
        order
    }

    /// Opens the switcher or moves its selection.
    pub fn switcher_step(&mut self, delta: isize) {
        if self.locked {
            return;
        }
        self.end_drag();
        self.close_overview();
        self.full_damage = true;
        if let Some(switcher) = &mut self.switcher {
            let count = switcher.windows.len() as isize;
            switcher.selected = (switcher.selected as isize + delta).rem_euclid(count) as usize;
            return;
        }
        let windows = self.switchable();
        if windows.is_empty() {
            return;
        }
        // The first one is where the user already is, unless on an empty workspace.
        let here = self.focused_window() == windows.first().copied();
        let from = if here || delta < 0 { 0 } else { -1 };
        let selected = (from + delta).rem_euclid(windows.len() as isize) as usize;
        self.switcher = Some(Switcher {
            windows,
            selected,
            mods: self.held_mods & !config::MOD_SHIFT,
            age: 0.0,
        });
        // Without a modifier there is nothing to release.
        self.switcher_mods_changed();
    }

    /// Picks the selected window once the modifier is up.
    pub fn switcher_mods_changed(&mut self) {
        if let Some(switcher) = &self.switcher
            && self.held_mods & switcher.mods == 0
        {
            self.switcher_pick();
        }
    }

    pub fn switcher_pick(&mut self) {
        let Some(switcher) = self.switcher.take() else {
            return;
        };
        self.full_damage = true;
        if !self.locked
            && let Some(id) = switcher.windows.get(switcher.selected)
        {
            self.zwlr_activate_window(*id);
        }
    }

    pub fn switcher_cancel(&mut self) {
        if self.switcher.take().is_some() {
            self.full_damage = true;
        }
    }

    /// Keys while the switcher is open, apart from its binds.
    pub fn switcher_key(&mut self, code: u32) {
        match code {
            KEY_ESC => self.switcher_cancel(),
            KEY_ENTER => self.switcher_pick(),
            KEY_LEFT => self.switcher_step(-1),
            KEY_RIGHT => self.switcher_step(1),
            _ => {}
        }
    }

    /// The window sizes the thumbnails are made for, and where these are.
    pub fn switcher_cells(&self) -> Option<Cells> {
        let switcher = self.switcher.as_ref()?;
        let sizes: Vec<_> = switcher
            .windows
            .iter()
            .map(|id| {
                self.windows
                    .iter()
                    .find(|entry| entry.id == *id)
                    .map(|entry| entry.window.geometry().size)
                    .unwrap_or_default()
            })
            .collect();
        Some(arrange(&sizes, self.output_size))
    }

    fn switcher_at(&self, pos: Point<f64, Logical>) -> Option<usize> {
        let (_, cells) = self.switcher_cells()?;
        cells.iter().position(|cell| cell.contains(pos))
    }

    /// The mouse was moved over the open switcher.
    pub fn switcher_hover(&mut self, pos: Point<f64, Logical>) {
        if let Some(index) = self.switcher_at(pos)
            && let Some(switcher) = &mut self.switcher
        {
            switcher.selected = index;
        }
    }

    /// A click or tap: picks what is there, or closes the switcher.
    pub fn switcher_click(&mut self, pos: Point<f64, Logical>) {
        if self.switcher_at(pos).is_some() {
            self.switcher_hover(pos);
            self.switcher_pick();
        } else {
            self.switcher_cancel();
        }
    }

    /// Advances the fade-in. Returns true while it runs.
    pub fn step_switcher(&mut self, dt: f64) -> bool {
        match &mut self.switcher {
            Some(switcher) if switcher.visibility() < 1.0 => {
                switcher.age += dt;
                true
            }
            _ => false,
        }
    }

    /// Closed windows leave the history and the open switcher.
    pub fn prune_switcher(&mut self) {
        let windows = &self.windows;
        let alive = |id: &WindowId| windows.iter().any(|entry| entry.id == *id);
        self.focus_history.retain(alive);
        let Some(switcher) = &mut self.switcher else {
            return;
        };
        let before = switcher.windows.iter().take(switcher.selected);
        let gone = before.filter(|id| !alive(id)).count();
        switcher.windows.retain(alive);
        switcher.selected -= gone;
        if switcher.windows.is_empty() {
            self.switcher = None;
        } else {
            switcher.selected = switcher.selected.min(switcher.windows.len() - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Action, Bind, Modifier},
        input::keyboard_input,
        test_support::TestServer,
    };
    use smithay::backend::input::KeyState;
    use std::collections::HashSet;

    const ALT: u32 = 56;
    const SHIFT: u32 = 42;
    const TAB: u32 = 15;

    /// Windows a, b, c; c has the focus, b had it before.
    fn server() -> (TestServer, Vec<WindowId>) {
        let mut server = TestServer::new();
        for name in ["a", "b", "c"] {
            server.toplevel_buffered(name, "app", 300, 200);
        }
        let bind = |mods: &[Modifier], action| Bind {
            mods: mods.to_vec(),
            key: TAB,
            action,
            repeat: false,
            locked: false,
        };
        server.state.config.binds = vec![
            bind(&[Modifier::Alt], Action::SwitcherNext),
            bind(&[Modifier::Alt, Modifier::Shift], Action::SwitcherPrev),
        ];
        let ids = server.state.windows.iter().map(|entry| entry.id).collect();
        (server, ids)
    }

    fn keys(server: &mut TestServer, keys: &[(u32, bool)]) {
        let mut consumed = HashSet::new();
        for (code, pressed) in keys {
            let state = if *pressed {
                KeyState::Pressed
            } else {
                KeyState::Released
            };
            keyboard_input(
                &mut server.state,
                &mut consumed,
                (code + 8).into(),
                state,
                0,
            );
        }
    }

    #[test]
    fn goes_back_and_forth_between_the_last_two_windows() {
        let (mut server, ids) = server();
        for expected in [ids[1], ids[2], ids[1]] {
            keys(&mut server, &[(ALT, true), (TAB, true), (TAB, false)]);
            assert!(server.state.switcher.is_some());
            assert_ne!(server.state.focused, Some(expected));
            keys(&mut server, &[(ALT, false)]);
            assert!(server.state.switcher.is_none());
            assert_eq!(server.state.focused, Some(expected));
        }
    }

    #[test]
    fn walks_both_ways_and_escape_changes_nothing() {
        let (mut server, ids) = server();
        let tab = [(TAB, true), (TAB, false)];
        keys(&mut server, &[(ALT, true)]);
        keys(&mut server, &tab);
        keys(&mut server, &tab);
        assert_eq!(server.state.switcher.as_ref().unwrap().selected, 2);
        keys(&mut server, &tab);
        assert_eq!(server.state.switcher.as_ref().unwrap().selected, 0);
        keys(&mut server, &[(SHIFT, true)]);
        keys(&mut server, &tab);
        assert_eq!(server.state.switcher.as_ref().unwrap().selected, 2);
        // Shift alone does not hold it open, nor does its release pick.
        keys(&mut server, &[(SHIFT, false)]);
        assert!(server.state.switcher.is_some());
        keys(
            &mut server,
            &[(KEY_ESC, true), (KEY_ESC, false), (ALT, false)],
        );
        assert!(server.state.switcher.is_none());
        assert_eq!(server.state.focused, Some(ids[2]));
    }

    #[test]
    fn reaches_other_workspaces_and_minimized_windows() {
        let (mut server, ids) = server();
        server.state.move_focused_to_workspace(1);
        let minimized = server.state.focused.unwrap();
        server.state.toggle_minimized();
        assert!(
            server
                .state
                .windows
                .iter()
                .any(|e| e.id == minimized && e.minimized)
        );
        for wanted in [ids[2], minimized] {
            keys(&mut server, &[(ALT, true), (TAB, true), (TAB, false)]);
            let switcher = server.state.switcher.as_mut().unwrap();
            assert_eq!(switcher.windows.len(), 3);
            switcher.selected = switcher
                .windows
                .iter()
                .position(|id| *id == wanted)
                .unwrap();
            keys(&mut server, &[(ALT, false)]);
            assert_eq!(server.state.focused_window(), Some(wanted));
        }
        assert_eq!(server.state.active_workspace, 0);
        assert!(!server.state.windows.iter().any(|e| e.minimized));
    }

    #[test]
    fn closed_windows_and_the_lock_screen_end_it() {
        let (mut server, ids) = server();
        keys(&mut server, &[(ALT, true), (TAB, true), (TAB, false)]);
        server.destroy_last_toplevel();
        server.state.prune_dead();
        let switcher = server.state.switcher.as_ref().unwrap();
        assert_eq!(switcher.windows[switcher.selected], ids[1]);
        assert_eq!(switcher.windows.len(), 2);

        server.state.release_input();
        assert!(server.state.switcher.is_none());
        server.state.locked = true;
        server.state.switcher_step(1);
        assert!(server.state.switcher.is_none());
    }

    #[test]
    fn a_click_picks_the_thumbnail_and_does_not_reach_a_window() {
        use crate::input::{pointer_button, pointer_motion};
        use smithay::backend::input::{ButtonState, MouseButton};
        let (mut server, ids) = server();
        keys(&mut server, &[(ALT, true), (TAB, true), (TAB, false)]);
        let (_, cells) = server.state.switcher_cells().unwrap();
        let cell = cells[2];
        let pos = cell.loc + Point::from((cell.size.w / 2.0, cell.size.h / 2.0));
        let pointer = server.state.seat.get_pointer().unwrap();
        server.pump_events();
        server.take_pointer_events();
        pointer_motion(&mut server.state, &pointer, pos, 1);
        assert_eq!(server.state.switcher.as_ref().unwrap().selected, 2);
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let left = Some(MouseButton::Left);
            pointer_button(&mut server.state, &pointer, left, 0x110, state, 2);
        }
        server.pump_events();
        assert_eq!(server.take_pointer_events(), []);
        assert_eq!(server.state.focused, Some(ids[0]));
    }

    #[test]
    fn thumbnails_fit_on_the_output_without_overlap() {
        let output = Size::from((1280, 720));
        let wide = Size::from((1280, 700));
        let tall = Size::from((100, 2000));
        for sizes in [
            vec![wide],
            vec![wide, tall, wide],
            vec![wide; 40],
            vec![Size::default()],
        ] {
            let (panel, cells) = arrange(&sizes, output);
            assert_eq!(cells.len(), sizes.len());
            assert!(Rectangle::from_size(output.to_f64()).contains_rect(panel));
            for (index, cell) in cells.iter().enumerate() {
                assert!(panel.contains_rect(*cell), "{cell:?} in {panel:?}");
                assert!(cells[..index].iter().all(|other| !other.overlaps(*cell)));
            }
        }
    }
}
