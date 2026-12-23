//! The overview: all workspaces side by side with their windows, live. A window
//! can be dragged from one to another.

use smithay::{
    desktop::layer_map_for_output,
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    anim::Spring,
    config,
    layout::WindowId,
    state::{Sora, usable_zone},
    zwlr_toplevel::ZwlrToplevelHandler,
};

const GAP: f64 = 24.0;
const MARGIN: f64 = 40.0;
/// A press that moves less is a click.
const CLICK: f64 = 6.0;

const KEY_ESC: u32 = 1;
const KEY_TAB: u32 = 15;
const KEY_Q: u32 = 16;
const KEY_ENTER: u32 = 28;
const KEY_SPACE: u32 = 57;
const KEY_UP: u32 = 103;
const KEY_LEFT: u32 = 105;
const KEY_RIGHT: u32 = 106;
const KEY_DOWN: u32 = 108;
const KEY_DELETE: u32 = 111;

pub struct Overview {
    /// 0: the workspace fills the output, 1: all of them are there.
    pub zoom: Spring,
    /// The workspace it zooms out of or into.
    anchor: usize,
    /// Marked with the pointer or the keys.
    pub workspace: usize,
    pub window: Option<WindowId>,
    /// Held window, where it was pressed, and the pointer.
    held: Option<Held>,
    /// The fingers on the touchpad hold the zoom.
    pulled: bool,
}

struct Held {
    window: WindowId,
    from: Point<f64, Logical>,
    at: Point<f64, Logical>,
    moved: bool,
}

impl Overview {
    /// Takes the input; false while it only zooms away.
    pub fn open(&self) -> bool {
        self.zoom.target > 0.5
    }
}

/// One cell per workspace, all as large as possible, in the middle of `area`.
/// They have the shape of the output.
pub fn arrange(
    count: usize,
    output: Size<i32, Logical>,
    area: Rectangle<i32, Logical>,
) -> Vec<Rectangle<f64, Logical>> {
    let output = Size::<f64, Logical>::from((output.w.max(1) as f64, output.h.max(1) as f64));
    let area = area.to_f64();
    let fit = |columns: usize| {
        let rows = count.div_ceil(columns);
        let across = area.size.w - MARGIN * 2.0 - GAP * (columns - 1) as f64;
        let down = area.size.h - MARGIN * 2.0 - GAP * (rows - 1) as f64;
        (across / columns as f64 / output.w).min(down / rows as f64 / output.h)
    };
    let columns = (1..=count.max(1))
        .max_by(|a, b| fit(*a).total_cmp(&fit(*b)))
        .unwrap_or(1);
    let zoom = fit(columns).max(0.02);
    let cell = Size::<f64, Logical>::from((output.w * zoom, output.h * zoom));
    let rows = count.div_ceil(columns);
    let height = rows as f64 * (cell.h + GAP) - GAP;
    (0..count)
        .map(|index| {
            let (row, column) = (index / columns, index % columns);
            let here = columns.min(count - row * columns);
            let width = here as f64 * (cell.w + GAP) - GAP;
            Rectangle::new(
                Point::from((
                    area.loc.x + (area.size.w - width) / 2.0 + column as f64 * (cell.w + GAP),
                    area.loc.y + (area.size.h - height) / 2.0 + row as f64 * (cell.h + GAP),
                )),
                cell,
            )
        })
        .collect()
}

/// A window in the overview.
pub struct Miniature {
    pub window: WindowId,
    pub rect: Rectangle<f64, Logical>,
    /// The cell it must not stick out of; none for the one that is dragged.
    pub cell: Option<usize>,
}

impl Sora {
    pub fn toggle_overview(&mut self) {
        let open = self.overview.as_ref().is_some_and(Overview::open);
        self.set_overview(!open);
    }

    pub fn set_overview(&mut self, on: bool) {
        if !on {
            self.close_overview();
            return;
        }
        if self.locked {
            return;
        }
        self.end_drag();
        self.switcher_cancel();
        self.dismiss_popup_grab();
        let active = self.active_workspace;
        let animation = self.config.animations.workspace;
        let mut zoom = Spring::appear(&animation);
        if let Some(leaving) = &self.overview {
            // Turned around half-way.
            zoom.start_at(leaving.zoom.value);
        }
        self.overview = Some(Overview {
            zoom,
            anchor: active,
            workspace: active,
            window: self.focused_window(),
            held: None,
            pulled: false,
        });
        self.full_damage = true;
    }

    /// The zoom follows the fingers.
    pub fn pull_overview(&mut self, at: f64) {
        if self.overview.is_none() {
            if at <= 0.0 {
                return;
            }
            self.set_overview(true);
        }
        if let Some(overview) = &mut self.overview {
            overview.pulled = true;
            overview.zoom.start_at(at);
            self.full_damage = true;
        }
    }

    /// The fingers have let go of it.
    pub fn release_overview(&mut self, open: bool) {
        if let Some(overview) = &mut self.overview {
            overview.pulled = false;
        }
        if !open {
            self.close_overview();
        }
    }

    /// Zooms into the active workspace.
    pub fn close_overview(&mut self) {
        let active = self.active_workspace;
        let animation = self.config.animations.workspace;
        let Some(overview) = &mut self.overview else {
            return;
        };
        overview.held = None;
        if overview.open() {
            overview.anchor = active;
            overview.zoom.turn(0.0, &animation);
        }
        self.full_damage = true;
        // The workspaces do not slide below it as well.
        self.ws_anim = None;
    }

    /// Advances the zoom. Returns true while it runs.
    pub fn step_overview(&mut self, dt: f64) -> bool {
        let Some(overview) = &mut self.overview else {
            return false;
        };
        if overview.pulled {
            return true;
        }
        let running = overview.zoom.step(dt);
        if !running && !overview.open() {
            self.overview = None;
            return true;
        }
        running
    }

    fn overview_cells(&self) -> Vec<Rectangle<f64, Logical>> {
        let zone = usable_zone(&layer_map_for_output(&self.output));
        arrange(self.layouts.len(), self.output_size, zone)
    }

    /// Where the cells are at this moment of the zoom.
    pub fn overview_places(&self) -> Vec<Rectangle<f64, Logical>> {
        let mut cells = self.overview_cells();
        let Some(overview) = &self.overview else {
            return cells;
        };
        let Some(anchor) = cells.get(overview.anchor).copied() else {
            return cells;
        };
        let at = overview.zoom.value;
        // The anchor goes from the whole output to its cell, the others with it.
        let mix = |from: f64, to: f64| from + (to - from) * at;
        let zoom = mix(self.output_size.w as f64, anchor.size.w) / anchor.size.w;
        let origin = (mix(0.0, anchor.loc.x), mix(0.0, anchor.loc.y));
        for cell in &mut cells {
            cell.loc = Point::from((
                origin.0 + (cell.loc.x - anchor.loc.x) * zoom,
                origin.1 + (cell.loc.y - anchor.loc.y) * zoom,
            ));
            cell.size = cell.size.upscale(zoom);
        }
        cells
    }

    /// The windows on `places`, lowest first.
    pub fn overview_windows(&self, places: &[Rectangle<f64, Logical>]) -> Vec<Miniature> {
        let zone = usable_zone(&layer_map_for_output(&self.output));
        let whole = Rectangle::from_size(self.output_size);
        let held = self.overview.as_ref().and_then(|overview| {
            let held = overview.held.as_ref().filter(|held| held.moved)?;
            Some((held.window, held.at - held.from))
        });
        let mut all = Vec::new();
        let mut last = None;
        for (index, place) in places.iter().enumerate() {
            // Tiles of a workspace that is not shown may be out of date.
            let mut tiles = Vec::new();
            self.layouts[index].for_each_window(zone, |id, rect| tiles.push((id, rect)));
            let zoom = place.size.w / self.output_size.w.max(1) as f64;
            for entry in &self.windows {
                if entry.workspace != index
                    || entry.minimized
                    || entry.utility
                    || entry.override_redirect
                {
                    continue;
                }
                let tile = tiles.iter().find(|(id, _)| *id == entry.id);
                let rect = match (index == self.active_workspace, tile) {
                    _ if entry.fullscreen => whole,
                    (false, Some((_, rect))) if !entry.maximized => *rect,
                    _ => entry.rect,
                };
                let mut rect = Rectangle::new(
                    place.loc + rect.loc.to_f64().upscale(zoom),
                    rect.size.to_f64().upscale(zoom),
                );
                let mut cell = Some(index);
                let dragged = held.filter(|(window, _)| *window == entry.id);
                if let Some((_, way)) = dragged {
                    rect.loc += way;
                    cell = None;
                }
                let miniature = Miniature {
                    window: entry.id,
                    rect,
                    cell,
                };
                if dragged.is_some() {
                    last = Some(miniature);
                } else {
                    all.push(miniature);
                }
            }
        }
        all.extend(last);
        all
    }

    fn overview_at(&self, pos: Point<f64, Logical>) -> (Option<usize>, Option<WindowId>) {
        let places = self.overview_places();
        let cell = places.iter().position(|cell| cell.contains(pos));
        let window = (self.overview_windows(&places).iter().rev())
            .find(|mini| cell.is_some() && mini.cell == cell && mini.rect.contains(pos))
            .map(|mini| mini.window);
        (cell, window)
    }

    /// True if the overview has the pointer at `pos`. Bars stay usable.
    pub fn overview_takes(&self, pos: Point<f64, Logical>) -> bool {
        self.overview.as_ref().is_some_and(|overview| {
            overview.open() && (overview.held.is_some() || self.layer_surface_at(pos).is_none())
        })
    }

    pub fn overview_hover(&mut self, pos: Point<f64, Logical>) {
        let (cell, window) = self.overview_at(pos);
        let Some(overview) = &mut self.overview else {
            return;
        };
        if let Some(held) = &mut overview.held {
            held.at = pos;
            let way = pos - held.from;
            held.moved |= way.x.hypot(way.y) > CLICK;
            if held.moved {
                overview.window = Some(held.window);
                overview.workspace = cell.unwrap_or(overview.workspace);
                self.full_damage = true;
                return;
            }
        }
        if let Some(cell) = cell {
            overview.workspace = cell;
        }
        overview.window = window;
        self.full_damage = true;
    }

    pub fn overview_press(&mut self, pos: Point<f64, Logical>) {
        self.overview_hover(pos);
        let (cell, window) = self.overview_at(pos);
        if let Some(overview) = &mut self.overview {
            overview.held = window.map(|window| Held {
                window,
                from: pos,
                at: pos,
                moved: false,
            });
        }
        if window.is_none() {
            // An empty place: that workspace. Beside them all: leave.
            match cell {
                Some(cell) => self.overview_pick(cell, None),
                None => self.close_overview(),
            }
        }
    }

    pub fn overview_release(&mut self, pos: Point<f64, Logical>) {
        let Some(held) = self.overview.as_mut().and_then(|over| over.held.take()) else {
            return;
        };
        self.full_damage = true;
        let (cell, _) = self.overview_at(pos);
        if !held.moved {
            let workspace = self.windows.iter().find(|entry| entry.id == held.window);
            if let Some(workspace) = workspace.map(|entry| entry.workspace) {
                self.overview_pick(workspace, Some(held.window));
            }
        } else if let Some(cell) = cell {
            self.release_special(held.window);
            self.move_window_to_workspace(held.window, cell);
        }
    }

    /// Closes the window at `pos`, like the middle button does in a taskbar.
    pub fn overview_close_window(&mut self, pos: Point<f64, Logical>) {
        if let (_, Some(window)) = self.overview_at(pos) {
            self.close_window(window);
        }
    }

    fn overview_pick(&mut self, workspace: usize, window: Option<WindowId>) {
        let serial = self.next_serial();
        self.switch_workspace(workspace, serial);
        if let Some(window) = window {
            self.zwlr_activate_window(window);
        }
        self.close_overview();
    }

    /// Goes to the next or previous window, on whatever workspace.
    fn overview_step(&mut self, delta: isize) {
        let mut windows: Vec<_> = (self.overview_windows(&self.overview_cells()).iter())
            .filter_map(|mini| Some((mini.cell?, mini.window)))
            .collect();
        windows.sort_by_key(|(cell, _)| *cell);
        let Some(overview) = &mut self.overview else {
            return;
        };
        if windows.is_empty() {
            return;
        }
        let count = windows.len() as isize;
        let now = (windows.iter()).position(|(_, window)| Some(*window) == overview.window);
        let next = match now {
            Some(now) => (now as isize + delta).rem_euclid(count),
            None if delta < 0 => count - 1,
            None => 0,
        };
        let (cell, window) = windows[next as usize];
        overview.workspace = cell;
        overview.window = Some(window);
    }

    /// The nearest workspace in a direction.
    fn overview_move(&mut self, dx: f64, dy: f64) {
        let cells = self.overview_cells();
        let Some(overview) = &mut self.overview else {
            return;
        };
        let middle =
            |cell: &Rectangle<f64, Logical>| cell.loc + cell.size.to_point().downscale(2.0);
        let Some(from) = cells.get(overview.workspace).map(middle) else {
            return;
        };
        let distance = |cell: &Rectangle<f64, Logical>| {
            let way = middle(cell) - from;
            let (along, aside) = if dx != 0.0 {
                (way.x * dx, way.y)
            } else {
                (way.y * dy, way.x)
            };
            (along > 1.0).then_some(along + aside.abs() * 3.0)
        };
        let next = (cells.iter().enumerate())
            .filter_map(|(index, cell)| Some((index, distance(cell)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = next {
            overview.workspace = index;
            let remembered = self.workspace_focus.get(index).copied().flatten();
            overview.window = remembered.filter(|id| {
                (self.windows.iter())
                    .any(|entry| entry.id == *id && entry.workspace == index && !entry.minimized)
            });
        }
    }

    /// Keys while the overview is open, apart from binds with a modifier.
    pub fn overview_key(&mut self, code: u32) {
        let Some((workspace, window)) =
            (self.overview.as_ref()).map(|overview| (overview.workspace, overview.window))
        else {
            return;
        };
        self.full_damage = true;
        let shift = self.held_mods & config::MOD_SHIFT != 0;
        match code {
            KEY_ESC => self.close_overview(),
            KEY_ENTER | KEY_SPACE => self.overview_pick(workspace, window),
            KEY_TAB => self.overview_step(if shift { -1 } else { 1 }),
            KEY_LEFT => self.overview_move(-1.0, 0.0),
            KEY_RIGHT => self.overview_move(1.0, 0.0),
            KEY_UP => self.overview_move(0.0, -1.0),
            KEY_DOWN => self.overview_move(0.0, 1.0),
            KEY_Q | KEY_DELETE => {
                if let Some(window) = window {
                    self.close_window(window);
                }
            }
            // 1 to 9; with shift the window goes there.
            2..=10 => {
                let index = code as usize - 2;
                if index >= self.layouts.len() {
                    return;
                }
                match window.filter(|_| shift) {
                    Some(window) => {
                        self.release_special(window);
                        self.move_window_to_workspace(window, index);
                        if let Some(overview) = &mut self.overview {
                            overview.workspace = index;
                        }
                    }
                    None => self.overview_pick(index, None),
                }
            }
            _ => {}
        }
    }

    /// Forgets windows that are gone.
    pub fn prune_overview(&mut self) {
        let windows = &self.windows;
        let alive = |id: WindowId| windows.iter().any(|entry| entry.id == id);
        if let Some(overview) = &mut self.overview {
            overview.window = overview.window.filter(|id| alive(*id));
            overview.held.take_if(|held| !alive(held.window));
            overview.workspace = overview.workspace.min(self.layouts.len().saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    #[test]
    fn cells_fill_the_area_without_touching() {
        let output = Size::from((1920, 1080));
        let area = Rectangle::new(Point::from((0, 0)), Size::from((1920, 1040)));
        for count in 1..=10 {
            let cells = arrange(count, output, area);
            assert_eq!(cells.len(), count);
            for (index, cell) in cells.iter().enumerate() {
                assert!(area.to_f64().contains_rect(*cell), "{count}: {cell:?}");
                assert!((cell.size.w / cell.size.h - 16.0 / 9.0).abs() < 0.01);
                assert!(cells[..index].iter().all(|other| !other.overlaps(*cell)));
            }
        }
        // Side by side on a wide screen.
        assert!(
            arrange(
                2,
                Size::from((3440, 1440)),
                Rectangle::from_size(Size::from((3440, 1440)))
            )[1]
            .loc
            .x > 1000.0
        );
        // Too small for anything must not panic.
        arrange(
            9,
            Size::from((0, 0)),
            Rectangle::from_size(Size::from((10, 10))),
        );
    }

    fn settle(server: &mut TestServer) {
        for _ in 0..300 {
            server.state.step_animations(1.0 / 60.0);
        }
    }

    fn middle(server: &TestServer, window: WindowId) -> Point<f64, Logical> {
        let places = server.state.overview_places();
        let all = server.state.overview_windows(&places);
        let mini = all.iter().find(|mini| mini.window == window).unwrap();
        mini.rect.loc + mini.rect.size.to_point().downscale(2.0)
    }

    fn server() -> (TestServer, Vec<WindowId>) {
        let mut server = TestServer::new();
        for name in ["a", "b"] {
            server.toplevel_buffered(name, "app", 300, 200);
        }
        let zone = server.state.tiling_zone();
        server.state.apply_layout(zone);
        let ids = server.state.windows.iter().map(|entry| entry.id).collect();
        (server, ids)
    }

    #[test]
    fn starts_as_the_workspace_and_ends_as_the_grid() {
        let (mut server, _) = server();
        server.state.toggle_overview();
        let near = |a: Rectangle<f64, Logical>, b: Rectangle<f64, Logical>| {
            let way = a.loc - b.loc;
            way.x.abs() + way.y.abs() + (a.size.w - b.size.w).abs() < 0.01
        };
        let whole = Rectangle::from_size(server.state.output_size.to_f64());
        assert!(near(server.state.overview_places()[0], whole));
        settle(&mut server);
        let cells = server.state.overview_cells();
        let places = server.state.overview_places();
        assert!(places.iter().zip(&cells).all(|(a, b)| near(*a, *b)));
        assert!(!server.state.animating(), "it rests");
        server.state.toggle_overview();
        assert!(!server.state.overview.as_ref().unwrap().open());
        settle(&mut server);
        assert!(server.state.overview.is_none());
    }

    #[test]
    fn a_window_is_dragged_to_another_workspace() {
        let (mut server, ids) = server();
        server.state.toggle_overview();
        settle(&mut server);
        let from = middle(&server, ids[0]);
        let cell = server.state.overview_cells()[2];
        let to = cell.loc + cell.size.to_point().downscale(2.0);
        server.state.overview_press(from);
        server.state.overview_hover(to);
        server.state.overview_release(to);
        assert_eq!(server.state.windows[0].workspace, 2);
        assert!(server.state.overview.as_ref().unwrap().open(), "stays open");
        // It is drawn where it is now.
        assert!(cell.contains(middle(&server, ids[0])));
    }

    #[test]
    fn a_click_goes_to_the_window_and_escape_nowhere() {
        let (mut server, ids) = server();
        assert_eq!(server.state.focused, Some(ids[1]));
        server.state.toggle_overview();
        settle(&mut server);
        server.state.overview_key(KEY_ESC);
        assert_eq!(server.state.focused, Some(ids[1]));
        settle(&mut server);
        server.state.toggle_overview();
        settle(&mut server);
        let at = middle(&server, ids[0]);
        server.state.overview_press(at);
        server.state.overview_release(at);
        assert_eq!(server.state.focused, Some(ids[0]));
        assert!(!server.state.overview.as_ref().unwrap().open());
    }

    #[test]
    fn keys_walk_and_pick() {
        let (mut server, ids) = server();
        server.state.toggle_overview();
        settle(&mut server);
        server.state.overview_key(KEY_TAB);
        assert_eq!(server.state.overview.as_ref().unwrap().window, Some(ids[0]));
        server.state.overview_key(KEY_RIGHT);
        assert_eq!(server.state.overview.as_ref().unwrap().workspace, 1);
        server.state.overview_key(KEY_ENTER);
        assert_eq!(server.state.active_workspace, 1);
        // A locked screen shows no windows.
        server.state.locked = true;
        server.state.overview = None;
        server.state.toggle_overview();
        assert!(server.state.overview.is_none());
    }
}
