//! Several screens.
//!
//! One screen is the current one: the pointer is on it, new windows and panels go
//! there, and its state lives in the fields of [`Sora`]. The others wait in
//! `Sora::screens`; `on_screen` puts one of them in place for as long as something is
//! computed or drawn for it. Every screen shows a workspace of its own, and all
//! coordinates are those of the screen: a window belongs to one screen only.

use std::mem;

use smithay::{
    desktop::layer_map_for_output,
    output::{Mode, Output, Scale as OutputScale},
    reexports::wayland_server::{Resource as _, protocol::wl_surface::WlSurface},
    utils::{Logical, Physical, Point, Rectangle, Serial, Size},
    wayland::session_lock::LockSurface,
};

use crate::{
    drag::DragKind,
    state::{Sora, WsAnim},
};

/// What a screen has of its own.
pub struct Screen {
    pub output: Output,
    pub output_size: Size<i32, Logical>,
    pub active_workspace: usize,
    pub ws_anim: Option<WsAnim>,
    pub layer_fx: Vec<crate::anim::LayerFx>,
    pub closing_layers: Vec<crate::anim::ClosingLayer>,
    pub lock_surfaces: Vec<LockSurface>,
    pub render_resources: Option<crate::render::RenderResources>,
    pub last_tiling_zone: Option<Rectangle<i32, Logical>>,
    pub layout_dirty: bool,
    pub layout_held: bool,
    pub full_damage: bool,
}

/// The size of a screen as windows see it.
pub fn logical_size(output: &Output) -> Size<i32, Logical> {
    let scale = output.current_scale().fractional_scale();
    let size = output
        .current_mode()
        .map_or((0, 0).into(), |mode| mode.size);
    Size::from((
        (size.w as f64 / scale).round() as i32,
        (size.h as f64 / scale).round() as i32,
    ))
}

/// Which screen: `next`, `prev` or its name.
pub fn pick<'a>(names: &[&'a str], wanted: &str) -> Option<&'a str> {
    // `names` begins with the current one.
    match wanted {
        "next" => names.get(1).copied(),
        "prev" => names.last().filter(|_| names.len() > 1).copied(),
        name => (names.iter().copied()).find(|other| other.eq_ignore_ascii_case(name)),
    }
}

impl Sora {
    fn swap_screen(&mut self, index: usize) {
        let Some(screen) = self.screens.get_mut(index) else {
            return;
        };
        mem::swap(&mut self.output, &mut screen.output);
        mem::swap(&mut self.output_size, &mut screen.output_size);
        mem::swap(&mut self.active_workspace, &mut screen.active_workspace);
        mem::swap(&mut self.ws_anim, &mut screen.ws_anim);
        mem::swap(&mut self.layer_fx, &mut screen.layer_fx);
        mem::swap(&mut self.closing_layers, &mut screen.closing_layers);
        mem::swap(&mut self.lock_surfaces, &mut screen.lock_surfaces);
        mem::swap(&mut self.render_resources, &mut screen.render_resources);
        mem::swap(&mut self.last_tiling_zone, &mut screen.last_tiling_zone);
        mem::swap(&mut self.layout_dirty, &mut screen.layout_dirty);
        mem::swap(&mut self.layout_held, &mut screen.layout_held);
        mem::swap(&mut self.full_damage, &mut screen.full_damage);
    }

    /// Runs something for the other screen `index`. The pointer, the overview and
    /// the window switcher stay on the current one.
    pub fn on_screen<R>(&mut self, index: usize, run: impl FnOnce(&mut Self) -> R) -> R {
        let overview = self.overview.take();
        let switcher = self.switcher.take();
        let zoom = self.zoom.take();
        let hidden = mem::replace(&mut self.pointer_hidden, true);
        let moved = mem::take(&mut self.pointer_damage);
        self.swap_screen(index);
        let result = run(self);
        self.swap_screen(index);
        self.overview = overview;
        self.switcher = switcher;
        self.zoom = zoom;
        self.pointer_hidden = hidden;
        self.pointer_damage = moved;
        result
    }

    /// Runs something for every screen, the current one first.
    pub fn each_screen(&mut self, mut run: impl FnMut(&mut Self)) {
        run(self);
        for index in 0..self.screens.len() {
            self.on_screen(index, &mut run);
        }
    }

    /// Runs something for the screen of `output`; none when it is gone.
    pub fn on_output<R>(&mut self, output: &Output, run: impl FnOnce(&mut Self) -> R) -> Option<R> {
        if self.output == *output {
            return Some(run(self));
        }
        let index = self.screens.iter().position(|s| s.output == *output)?;
        Some(self.on_screen(index, run))
    }

    /// The current one first.
    pub fn outputs(&self) -> impl Iterator<Item = &Output> {
        std::iter::once(&self.output).chain(self.screens.iter().map(|screen| &screen.output))
    }

    pub fn left_to_right(&self) -> Vec<Output> {
        let mut outputs: Vec<Output> = self.outputs().cloned().collect();
        outputs.sort_by_key(|output| (output.current_location().x, output.current_location().y));
        outputs
    }

    /// The screen that shows this layer surface, or the one it belongs to as a
    /// popup or subsurface.
    pub fn output_of_layer(&self, surface: &WlSurface) -> Option<Output> {
        use smithay::desktop::WindowSurfaceType;
        self.outputs()
            .find(|output| {
                layer_map_for_output(output)
                    .layer_for_surface(surface, WindowSurfaceType::ALL)
                    .is_some()
            })
            .cloned()
    }

    /// The screen on which `workspace` is; hidden ones come up on the current one.
    pub fn output_of_workspace(&self, workspace: usize) -> &Output {
        (self.screens.iter())
            .find(|screen| screen.active_workspace == workspace)
            .map_or(&self.output, |screen| &screen.output)
    }

    pub fn workspace_visible(&self, workspace: usize) -> bool {
        self.active_workspace == workspace || self.elsewhere(workspace).is_some()
    }

    /// The other screen that shows `workspace`.
    pub fn elsewhere(&self, workspace: usize) -> Option<usize> {
        (self.screens.iter()).position(|screen| screen.active_workspace == workspace)
    }

    /// Changes that are not known to belong to one screen count for all.
    pub fn share_damage(&mut self) {
        for screen in &mut self.screens {
            screen.full_damage |= self.full_damage;
            screen.layout_dirty |= self.layout_dirty;
        }
    }

    /// A new screen, right of the others unless the settings say where. It gets the
    /// first workspace nobody shows. False: every workspace is on a screen already.
    pub fn add_screen(&mut self, output: Output, size: Size<i32, Logical>) -> bool {
        let Some(workspace) = (0..self.layouts.len()).find(|ws| !self.workspace_visible(*ws))
        else {
            return false;
        };
        let global = output.create_global::<Self>(&self.display_handle);
        self.output_globals.push((output.clone(), global));
        tracing::info!(name = %output.name(), ?size, workspace, "screen added");
        self.screens.push(Screen {
            output,
            output_size: size,
            active_workspace: workspace,
            ws_anim: None,
            layer_fx: Vec::new(),
            closing_layers: Vec::new(),
            lock_surfaces: Vec::new(),
            render_resources: None,
            last_tiling_zone: None,
            layout_dirty: true,
            layout_held: false,
            full_damage: true,
        });
        self.arrange_screens();
        true
    }

    /// The screen was unplugged. Its workspace is hidden then; nothing is lost.
    /// False: it is the last one and stays.
    pub fn remove_screen(&mut self, output: &Output) -> bool {
        if self.output == *output {
            if self.screens.is_empty() {
                return false;
            }
            self.end_drag();
            let serial = self.next_serial();
            self.focus_screen(0, None, serial);
        }
        let Some(index) = self.screens.iter().position(|s| s.output == *output) else {
            return true;
        };
        self.screens.remove(index);
        self.forget_output(output);
        self.layout_dirty = true;
        self.full_damage = true;
        true
    }

    fn forget_output(&mut self, output: &Output) {
        // Panels are for one screen; the shell makes new ones.
        for layer in layer_map_for_output(output).layers() {
            layer.layer_surface().send_close();
        }
        for (_, global) in self
            .output_globals
            .extract_if(.., |(known, _)| known == output)
        {
            // Not removed: a client may be binding it this moment.
            self.display_handle.disable_global::<Self>(global);
        }
        self.screencopy.fail(output);
        tracing::info!(name = %output.name(), "screen removed");
    }

    /// Puts the screens beside each other: where `[[monitor]]` wants them, and the
    /// others right of those in the order they have.
    pub fn arrange_screens(&mut self) {
        let outputs = self.left_to_right();
        // One rule for all would put them on top of each other.
        let several = outputs.len() > 1;
        let wanted = |output: &Output| {
            let name = output.name();
            let monitor = self.config.monitor_for(&name)?;
            let named = monitor.name.eq_ignore_ascii_case(&name);
            let place = Point::from((monitor.x?, monitor.y.unwrap_or(0)));
            (named || !several).then_some(place)
        };
        let (placed, rest): (Vec<_>, Vec<_>) = (outputs.into_iter())
            .map(|output| (wanted(&output), output))
            .partition(|(place, _)| place.is_some());
        let mut frames: Vec<Rectangle<i32, Logical>> = Vec::new();
        for (place, output) in placed.into_iter().chain(rest) {
            let size = logical_size(&output);
            let free = |place: &Point<i32, Logical>| {
                let frame = Rectangle::new(*place, size);
                !frames.iter().any(|other| other.overlaps(frame))
            };
            let place = place.filter(free).unwrap_or_else(|| {
                let right = frames.iter().map(|frame| frame.loc.x + frame.size.w).max();
                Point::from((right.unwrap_or(0), 0))
            });
            frames.push(Rectangle::new(place, size));
            if output.current_location() != place {
                output.change_current_state(None, None, None, Some(place));
            }
        }
    }

    /// Takes over a new mode or scale of the current screen.
    pub fn fit_screen(&mut self) {
        self.output_size = logical_size(&self.output);
        if self.locked {
            self.resize_lock_surfaces();
        }
        self.layout_dirty = true;
        self.full_damage = true;
    }

    /// The window of a nested sora: every screen gets a column of it.
    pub fn split_window(&mut self, window: Size<i32, Physical>, scale: f64, refresh: i32) {
        self.arrange_screens();
        let outputs = self.left_to_right();
        let count = outputs.len() as i32;
        for (index, output) in outputs.iter().enumerate() {
            let index = index as i32;
            let left = window.w * index / count;
            let size = Size::from((window.w * (index + 1) / count - left, window.h));
            let place = (count > 1).then(|| Point::from(((left as f64 / scale).round() as i32, 0)));
            output.change_current_state(
                Some(Mode { size, refresh }),
                None,
                Some(OutputScale::Fractional(scale)),
                place,
            );
            self.on_output(output, Self::fit_screen);
        }
    }

    /// A touch screen is part of the built-in display.
    pub fn focus_touch_screen(&mut self) {
        let built_in = |output: &Output| {
            let name = output.name();
            ["eDP", "LVDS", "DSI"]
                .iter()
                .any(|kind| name.starts_with(kind))
        };
        if !built_in(&self.output)
            && let Some(index) = (self.screens.iter()).position(|screen| built_in(&screen.output))
        {
            let serial = self.next_serial();
            self.focus_screen(index, None, serial);
        }
    }

    /// Where the screens are beside each other, the current one first.
    fn frames(&self) -> impl Iterator<Item = Rectangle<i32, Logical>> {
        std::iter::once((&self.output, self.output_size))
            .chain((self.screens.iter()).map(|screen| (&screen.output, screen.output_size)))
            .map(|(output, size)| Rectangle::new(output.current_location(), size))
    }

    /// Fewer workspaces than before: no screen may show a missing one, and no two
    /// the same.
    pub fn repair_screens(&mut self) {
        let count = self.layouts.len();
        for index in 0..self.screens.len() {
            let shown = self.screens[index].active_workspace;
            let taken = |state: &Self, ws: usize| {
                state.active_workspace == ws
                    || (state.screens.iter().enumerate())
                        .any(|(other, screen)| other != index && screen.active_workspace == ws)
            };
            if (shown >= count || taken(self, shown))
                && let Some(free) = (0..count).find(|ws| !taken(self, *ws))
            {
                self.screens[index].active_workspace = free;
                self.screens[index].ws_anim = None;
                self.screens[index].layout_dirty = true;
            }
        }
        // More screens than workspaces: the rest has nothing to show.
        while self.screens.len() >= count.max(1) {
            if let Some(screen) = self.screens.pop() {
                self.forget_output(&screen.output);
            }
        }
    }

    /// Makes another screen the current one. The pointer goes to `at`, or to the
    /// middle.
    pub fn focus_screen(&mut self, index: usize, at: Option<Point<f64, Logical>>, serial: Serial) {
        if index >= self.screens.len() {
            return;
        }
        self.cancel_gesture();
        self.switcher_cancel();
        self.close_overview();
        if let Some(id) = self.focused_window() {
            self.workspace_focus[self.active_workspace] = Some(id);
        }
        // Drawn once more without the pointer.
        self.full_damage = true;
        self.swap_screen(index);
        self.full_damage = true;
        self.pointer_pos = at.unwrap_or_else(|| {
            Point::from((
                self.output_size.w as f64 / 2.0,
                self.output_size.h as f64 / 2.0,
            ))
        });
        if self.locked {
            self.restore_window_keyboard_focus(serial);
        } else if self.drag.is_none() {
            self.focus_workspace(self.active_workspace, serial);
        }
    }

    /// `next`, `prev` or a name.
    fn find_screen(&self, wanted: &str) -> Option<usize> {
        let names: Vec<String> = self.outputs().map(|output| output.name()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let name = pick(&names, wanted)?;
        // Without the current one.
        names
            .iter()
            .position(|other| *other == name)?
            .checked_sub(1)
    }

    /// False: there is no such other screen.
    pub fn go_to_screen(&mut self, wanted: &str) -> bool {
        let Some(index) = self.find_screen(wanted) else {
            return false;
        };
        self.end_drag();
        let serial = self.next_serial();
        self.focus_screen(index, None, serial);
        true
    }

    /// Moves the focused window to the workspace another screen shows.
    pub fn move_to_screen(&mut self, wanted: &str) -> bool {
        let Some(index) = self.find_screen(wanted) else {
            return false;
        };
        self.move_focused_to_workspace(self.screens[index].active_workspace);
        true
    }

    /// The pointer leaves the screen at `pos`: goes on to the next one, if there is
    /// one and nothing holds it here. Gives back where it is then.
    pub fn cross_screens(&mut self, pos: Point<f64, Logical>, held: bool) -> Point<f64, Logical> {
        let here = Rectangle::from_size(self.output_size).to_f64();
        if self.screens.is_empty()
            || here.contains(pos)
            || held
            || self.switcher.is_some()
            || self.overview.is_some()
            || self.gesture.is_some()
        {
            return pos;
        }
        let dragged = match &self.drag {
            None => None,
            Some(grab) if matches!(grab.kind, DragKind::Move | DragKind::LiftedTile) => {
                Some(grab.window)
            }
            // Borders and sizes belong to this screen.
            Some(_) => return pos,
        };
        let global = pos + self.output.current_location().to_f64();
        let Some(index) = (self.frames().skip(1)).position(|frame| frame.to_f64().contains(global))
        else {
            return pos;
        };
        let serial = self.next_serial();
        let local = global - self.screens[index].output.current_location().to_f64();
        self.focus_screen(index, Some(local), serial);
        if let Some(id) = dragged {
            let workspace = self.active_workspace;
            if let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) {
                entry.workspace = workspace;
                // It hangs on the pointer: no flight across the new screen.
                entry.motion = None;
                entry.dirty = true;
            }
        }
        local
    }

    /// The lock surface that takes the keyboard: of this screen, else any.
    pub fn lock_surface(&self) -> Option<WlSurface> {
        (self.lock_surfaces.iter())
            .chain(self.screens.iter().flat_map(|screen| &screen.lock_surfaces))
            .map(|surface| surface.wl_surface().clone())
            .find(|surface| surface.is_alive())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    /// The test screen (1000x800) and a second one right of it.
    fn two_screens() -> TestServer {
        let mut server = TestServer::new();
        server.add_output("SECOND", (600, 500));
        server
    }

    #[test]
    fn screens_are_found_by_name_and_order() {
        let names = ["A", "B", "C"];
        assert_eq!(pick(&names, "next"), Some("B"));
        assert_eq!(pick(&names, "prev"), Some("C"));
        assert_eq!(pick(&names, "c"), Some("C"));
        assert_eq!(pick(&names, "D"), None);
        assert_eq!(pick(&names[..1], "next"), None);
        assert_eq!(pick(&names[..1], "prev"), None);
    }

    #[test]
    fn every_screen_has_a_workspace_and_tiles_of_its_own() {
        let mut server = two_screens();
        let first = server.state.output.clone();
        assert_eq!(
            (
                server.state.active_workspace,
                server.state.screens[0].active_workspace
            ),
            (0, 1)
        );
        server.toplevel("A", "a");
        assert!(server.state.go_to_screen("second"));
        assert_eq!(server.state.pointer_pos, Point::from((300.0, 250.0)));
        assert_eq!(server.state.focused, None);
        server.toplevel("B", "b");
        server.state.share_damage();
        server.state.each_screen(|state| state.update_workarea());
        let size = |server: &TestServer, title: &str| {
            let entry = server.state.windows.iter().find(|e| e.title == title);
            let entry = entry.unwrap();
            (entry.workspace, entry.rect.size.w, entry.rect.size.h)
        };
        let whole = server.state.screens[0].output_size;
        assert_eq!(size(&server, "A"), (0, whole.w, whole.h));
        assert_eq!(size(&server, "B"), (1, 600, 500));
        // The workspace of the other screen is where that screen is.
        let serial = server.state.next_serial();
        server.state.switch_workspace(0, serial);
        assert_eq!(server.state.output, first);
        let a = server
            .state
            .windows
            .iter()
            .find(|e| e.title == "A")
            .unwrap();
        assert_eq!(server.state.focused, Some(a.id));
        // Over to the second screen, and it stays with its new workspace.
        assert!(server.state.move_to_screen("next"));
        assert_eq!(size(&server, "A").0, 1);
        assert!(!server.state.move_to_screen("no-such-screen"));
    }

    #[test]
    fn the_pointer_crosses_only_when_nothing_holds_it() {
        let mut server = two_screens();
        let width = server.state.output_size.w as f64;
        let beyond = Point::from((width + 40.0, 100.0));
        assert_eq!(server.state.cross_screens(beyond, true), beyond);
        // Below the smaller screen is nothing.
        let low = Point::from((width + 40.0, 700.0));
        assert_eq!(server.state.cross_screens(low, false), low);
        assert_eq!(server.state.active_workspace, 0);
        let there = server.state.cross_screens(beyond, false);
        assert_eq!(there, Point::from((40.0, 100.0)));
        assert_eq!(server.state.active_workspace, 1);
        let back = server
            .state
            .cross_screens(Point::from((-5.0, 100.0)), false);
        assert_eq!(back, Point::from((width - 5.0, 100.0)));
        assert_eq!(server.state.active_workspace, 0);
    }

    #[test]
    fn settings_place_the_screens_but_never_on_top_of_each_other() {
        let mut server = two_screens();
        let first = server.state.output.clone();
        let second = server.state.screens[0].output.clone();
        let rule = |name: &str, x, y| crate::config::MonitorConfig {
            name: name.to_string(),
            x: Some(x),
            y: Some(y),
            ..Default::default()
        };
        let places = |server: &mut TestServer| {
            server.state.arrange_screens();
            let place =
                |output: &Output| (output.current_location().x, output.current_location().y);
            (place(&first), place(&second))
        };
        let width = server.state.output_size.w;
        server.state.config.monitors = vec![rule("*", 0, 0)];
        assert_eq!(places(&mut server), ((0, 0), (width, 0)));
        server.state.config.monitors = vec![rule("SECOND", -600, 50)];
        assert_eq!(places(&mut server), ((0, 0), (-600, 50)));
        server.state.config.monitors = vec![rule("SECOND", 0, 0), rule(&first.name(), 600, 0)];
        assert_eq!(places(&mut server), ((600, 0), (0, 0)));
        server.state.config.monitors = vec![rule("SECOND", 0, 0), rule(&first.name(), 100, 0)];
        assert_eq!(places(&mut server), ((600, 0), (0, 0)));
    }

    #[test]
    fn a_dragged_window_comes_along() {
        let mut server = two_screens();
        server.toplevel("A", "a");
        let area = server.state.tiling_zone();
        server.state.toggle_floating(area);
        // Smaller than the other screen, or it would be held at its corner.
        server.state.windows[0].rect.size = (200, 200).into();
        let entry = &server.state.windows[0];
        let (id, at) = (
            entry.id,
            entry.rect.loc.to_f64() + Point::from((20.0, 20.0)),
        );
        server.state.start_drag(id, false, 1, at);
        let beyond = Point::from((server.state.output_size.w as f64 + 90.0, 90.0));
        let local = server.state.cross_screens(beyond, false);
        let grab = server.state.drag.clone().unwrap();
        server.state.apply_drag(&grab, local);
        assert_eq!(server.state.windows[0].workspace, 1);
        assert_eq!(server.state.windows[0].rect.loc, Point::from((70, 70)));
        server.state.end_drag();
    }

    #[test]
    fn floating_windows_keep_to_their_own_screen() {
        let mut server = two_screens();
        server.toplevel("A", "a");
        let area = server.state.tiling_zone();
        server.state.toggle_floating(area);
        let big = Rectangle::new((150, 200).into(), (800, 590).into());
        server.state.windows[0].rect = big;
        server.state.layout_dirty = true;
        server.state.share_damage();
        server.state.each_screen(Sora::update_workarea);
        assert_eq!(server.state.windows[0].rect, big);
        // It has to fit where it goes.
        assert!(server.state.move_to_screen("next"));
        server.state.share_damage();
        server.state.each_screen(Sora::update_workarea);
        let small = Rectangle::from_size(server.state.screens[0].output_size);
        assert!(small.contains_rect(server.state.windows[0].rect));
    }

    #[test]
    fn an_unplugged_screen_leaves_its_windows() {
        let mut server = two_screens();
        let first = server.state.output.clone();
        server.state.go_to_screen("next");
        server.toplevel("B", "b");
        let second = server.state.output.clone();
        assert!(server.state.remove_screen(&second));
        assert_eq!(server.state.output, first);
        assert!(server.state.screens.is_empty());
        assert_eq!(server.state.windows[0].workspace, 1);
        assert!(!server.state.workspace_visible(1));
        // The last one stays, whatever happens to its cable.
        assert!(!server.state.remove_screen(&first));
        let serial = server.state.next_serial();
        server.state.switch_workspace(1, serial);
        assert_eq!(server.state.focused, Some(server.state.windows[0].id));
    }

    #[test]
    fn fewer_workspaces_never_leave_two_screens_with_the_same() {
        let mut server = two_screens();
        let serial = server.state.next_serial();
        server.state.switch_workspace(2, serial);
        server.state.set_workspace_count(2);
        let shown = [
            server.state.active_workspace,
            server.state.screens[0].active_workspace,
        ];
        assert!(shown == [0, 1] || shown == [1, 0], "{shown:?}");
        server.state.set_workspace_count(1);
        assert!(server.state.screens.is_empty());
        assert_eq!(server.state.active_workspace, 0);
    }
}
