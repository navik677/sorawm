//! XWayland integration: spawns Xwayland, starts the smithay X11 window
//! manager and maps X11 windows into sora's window/tiling model.

use std::{os::unix::io::OwnedFd, process::Stdio, time::Instant};

use smithay::{
    desktop::Window,
    reexports::calloop::LoopHandle,
    utils::{Logical, Rectangle, Size},
    wayland::{
        selection::{
            SelectionSource, SelectionTarget,
            data_device::{
                clear_data_device_selection, request_data_device_client_selection,
                set_data_device_selection,
            },
            primary_selection::{
                clear_primary_selection, request_primary_client_selection, set_primary_selection,
            },
        },
        xwayland_shell::XWaylandShellHandler,
    },
    xwayland::{
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
        xwm::{Reorder, ResizeEdge as X11ResizeEdge, WmWindowProperty, WmWindowType, XwmId},
    },
};

use crate::{
    App,
    state::{Sora, WindowEntry, WindowStates},
};

/// Marks windows whose geometry smithay has right.
struct Measured;

/// Smithay cuts the scale down to a whole number when it measures a window that was just
/// created, so at 1.5 the window is half as large again, and as far away. Later
/// notifications are right, but menus are often mapped without any.
fn created_geometry(geometry: Rectangle<i32, Logical>, scale: f64) -> Rectangle<i32, Logical> {
    let pixels = geometry.to_f64().upscale(scale.trunc());
    pixels.downscale(scale).to_i32_round()
}

pub fn start(app: &mut App, handle: &LoopHandle<'static, App>) {
    let (xwayland, client) = match XWayland::spawn(
        &app.state.display_handle,
        None,
        std::iter::empty::<(String, String)>(),
        true,
        Stdio::null(),
        Stdio::null(),
        |_| (),
    ) {
        Ok(pair) => pair,
        Err(err) => {
            tracing::warn!(error = %err, "failed to spawn XWayland");
            return;
        }
    };
    app.state.x_display = Some(xwayland.display_number());
    tracing::info!(display = xwayland.display_number(), "XWayland spawned");
    let loop_handle = handle.clone();
    if let Err(err) = handle.insert_source(xwayland, move |event, _, app: &mut App| match event {
        XWaylandEvent::Ready {
            x11_socket,
            display_number,
        } => {
            app.state.x_display = Some(display_number);
            let scale = app.state.output.current_scale().fractional_scale();
            app.state.xwayland_client = Some(client.clone());
            app.state.set_xwayland_scale(scale);
            match X11Wm::start_wm(loop_handle.clone(), x11_socket, client.clone()) {
                Ok(wm) => {
                    app.state.xwm = Some(wm);
                    app.state.xwm_handle = Some(loop_handle.clone());
                    tracing::info!(display_number, "XWayland ready, X11 WM started");
                }
                Err(err) => tracing::warn!(error = %err, "X11 WM start failed"),
            }
        }
        XWaylandEvent::Error => tracing::warn!("XWayland failed to start"),
    }) {
        tracing::warn!(error = %err, "failed to insert XWayland source");
    }
}

impl Sora {
    /// Makes Xwayland render at the output scale. Call before the output
    /// itself changes: the sizes advertised to Xwayland are converted with it.
    pub fn set_xwayland_scale(&mut self, scale: f64) {
        use smithay::wayland::compositor::CompositorHandler;
        let Some(client) = self.xwayland_client.clone() else {
            return;
        };
        let current = self.client_compositor_state(&client);
        // Below 1 smithay would divide by zero, see `created_geometry`.
        let scale = scale.max(1.0);
        if current.client_scale() == scale {
            return;
        }
        current.set_client_scale(scale);
        // Logical geometry is unchanged, so the layout pass sees no
        // difference: push the new pixel geometry to existing windows here.
        for entry in &self.windows {
            if let Some(x11) = entry.window.x11_surface()
                && !entry.override_redirect
            {
                let _ = x11.configure(Some(x11.geometry()));
            }
        }
    }

    /// Where a window is that was only just created, or moved since.
    fn x11_geometry(&self, surface: &X11Surface) -> Rectangle<i32, Logical> {
        use smithay::wayland::compositor::CompositorHandler;
        let geometry = surface.geometry();
        match &self.xwayland_client {
            Some(client) if surface.user_data().get::<Measured>().is_none() => {
                let scale = self.client_compositor_state(client).client_scale();
                created_geometry(geometry, scale)
            }
            _ => geometry,
        }
    }

    fn x11_window_index(&self, surface: &X11Surface) -> Option<usize> {
        self.windows
            .iter()
            .position(|entry| entry.window.x11_surface() == Some(surface))
    }

    fn x11_window_id(&self, surface: &X11Surface) -> Option<crate::layout::WindowId> {
        let index = self.x11_window_index(surface)?;
        Some(self.windows[index].id)
    }

    fn add_x11_window(&mut self, surface: X11Surface, floating: bool, override_redirect: bool) {
        let title = surface.title();
        let mut app_id = surface.class().to_lowercase();
        if app_id.is_empty() {
            app_id = surface.instance().to_lowercase();
        }
        let geometry = self.x11_geometry(&surface);
        tracing::info!(
            title = %title,
            app_id = %app_id,
            ?geometry,
            floating,
            override_redirect,
            "x11 window mapped"
        );
        self.next_window_id += 1;
        let id = self.next_window_id;
        let index = self.windows.len();
        let workspace = self.active_workspace;
        let window = Window::new_x11_window(surface);
        let foreign = self
            .foreign_toplevel
            .new_toplevel::<Sora>(title.clone(), app_id.clone());
        let zwlr = self
            .zwlr_toplevel
            .new_handle::<Sora>(id, title.clone(), app_id.clone());
        self.windows.push(WindowEntry {
            id,
            window,
            alpha: crate::anim::Spring::appear(&self.config.animations.window_open),
            fx: crate::anim::WindowFx::new(&self.config.animations),
            motion: None,
            late_configure: false,
            snapshot: None,
            title,
            app_id,
            foreign,
            zwlr,
            loc: geometry.loc,
            rect: if floating || override_redirect {
                geometry
            } else {
                Rectangle::from_size(Size::from((0, 0)))
            },
            workspace,
            floating,
            maximized: false,
            fullscreen: false,
            minimized: false,
            utility: false,
            opacity: 1.0,
            born: Instant::now(),
            rules_applied: true,
            restore_rect: None,
            override_redirect,
            special: None,
            pinned: false,
            pseudo: None,
            dirty: true,
        });
        if !floating && !override_redirect {
            let focus = self.layouts[workspace].focus();
            let orientation = self.insert_orientation(workspace);
            self.layouts[workspace].insert(id, focus, orientation);
        }
        self.layout_dirty = true;
        self.full_damage = true;
        if override_redirect {
            // Menus and tooltips are not taskbar entries.
            let entry = &self.windows[index];
            self.foreign_toplevel.remove_toplevel(&entry.foreign);
            entry.zwlr.send_closed();
            self.zwlr_toplevel.remove(&entry.zwlr);
        } else {
            // Focus first: a rule may move the window to another workspace,
            // which hands focus back to a visible window.
            let serial = self.next_serial();
            self.focus_window(index, serial);
            self.apply_window_rules(id);
        }
    }

    fn remove_x11_window(&mut self, surface: &X11Surface) {
        let Some(index) = self.x11_window_index(surface) else {
            return;
        };
        let entry = self.windows.remove(index);
        let id = entry.id;
        tracing::info!(id, title = %entry.title, "x11 window removed");
        self.foreign_toplevel.remove_toplevel(&entry.foreign);
        entry.zwlr.send_closed();
        self.zwlr_toplevel.remove(&entry.zwlr);
        self.animate_close(entry);
        self.solid_cache.retain(|(wid, _), _| *wid != id);
        for layout in &mut self.layouts {
            layout.remove(id);
        }
        for slot in &mut self.workspace_focus {
            if *slot == Some(id) {
                *slot = None;
            }
        }
        if self.focused == Some(id) {
            self.focused = None;
            let serial = self.next_serial();
            if let Some(next_id) = self.focus_order(self.active_workspace).into_iter().next()
                && let Some(next_index) = self.windows.iter().position(|e| e.id == next_id)
            {
                self.focus_window(next_index, serial);
            } else {
                self.clear_focus(serial);
            }
        }
        self.layout_dirty = true;
        self.full_damage = true;
    }

    fn refresh_x11_meta(&mut self, xwm: XwmId, surface: &X11Surface, property: WmWindowProperty) {
        let _ = xwm;
        let Some(index) = self.x11_window_index(surface) else {
            return;
        };
        let entry = &mut self.windows[index];
        match property {
            WmWindowProperty::Title => {
                entry.title = surface.title();
                entry.foreign.send_title(&entry.title);
                entry.foreign.send_done();
                entry.zwlr.send_title(&entry.title);
            }
            WmWindowProperty::Class | WmWindowProperty::Pid => {
                let class = surface.class().to_lowercase();
                entry.app_id = if class.is_empty() {
                    surface.instance().to_lowercase()
                } else {
                    class
                };
                entry.foreign.send_app_id(&entry.app_id);
                entry.foreign.send_done();
                entry.zwlr.send_app_id(&entry.app_id);
            }
            _ => {}
        }
    }

    fn set_x11_states(&mut self, surface: &X11Surface, f: impl FnOnce(&mut WindowStates)) {
        let Some(id) = self.x11_window_id(surface) else {
            return;
        };
        let Some(entry) = self.windows.iter().find(|entry| entry.id == id) else {
            return;
        };
        let mut states = WindowStates {
            maximized: entry.maximized,
            fullscreen: entry.fullscreen,
            minimized: entry.minimized,
        };
        f(&mut states);
        self.set_window_states(id, states);
    }
}

impl XWaylandShellHandler for Sora {
    fn xwayland_shell_state(
        &mut self,
    ) -> &mut smithay::wayland::xwayland_shell::XWaylandShellState {
        &mut self.xwayland_shell_state
    }

    fn surface_associated(
        &mut self,
        _xwm: XwmId,
        _wl_surface: smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
        surface: X11Surface,
    ) {
        if let Some(index) = self.x11_window_index(&surface) {
            self.windows[index].dirty = true;
            self.windows[index].window.on_commit();
            let id = self.windows[index].id;
            if self.focused == Some(id) {
                // If the map request focused the window before its Wayland
                // surface was associated, re-send keyboard enter/focus now.
                let serial = self.next_serial();
                self.restore_window_keyboard_focus(serial);
            }
        }
        self.full_damage = true;
    }
}

impl XwmHandler for Sora {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        // Only the window manager itself asks, and it is never taken away again.
        self.xwm.as_mut().expect("XWM not started")
    }

    fn new_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let geometry = self.x11_geometry(&window);
        if geometry == window.geometry() || window.configure(Some(geometry)).is_ok() {
            window.user_data().insert_if_missing(|| Measured);
        }
    }

    fn new_override_redirect_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn map_window_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Err(err) = window.set_mapped(true) {
            tracing::warn!(error = ?err, "X11 set_mapped failed");
            return;
        }
        let floating = window.is_transient_for().is_some()
            || window
                .window_type()
                .is_some_and(|kind| !matches!(kind, WmWindowType::Normal));
        self.add_x11_window(window, floating, false);
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.add_x11_window(window, true, true);
    }

    fn unmapped_window(&mut self, _xwm: XwmId, window: X11Surface) {
        if !window.is_override_redirect() {
            let _ = window.set_mapped(false);
        }
        self.remove_x11_window(&window);
    }

    fn destroyed_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.remove_x11_window(&window);
    }

    fn configure_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        _x: Option<i32>,
        _y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        // Tiled, maximized and fullscreen geometry belongs to the compositor:
        // answer with the current rect instead of letting the client resize
        // itself out of its tile.
        if let Some(index) = self.x11_window_index(&window) {
            let entry = &self.windows[index];
            if (!entry.floating || entry.maximized || entry.fullscreen)
                && entry.rect.size.w > 0
                && entry.rect.size.h > 0
            {
                let _ = window.configure(Some(entry.rect));
                return;
            }
        }
        let mut geometry = window.geometry();
        if let Some(w) = w {
            geometry.size.w = w as i32;
        }
        if let Some(h) = h {
            geometry.size.h = h as i32;
        }
        let _ = window.configure(Some(geometry));
    }

    fn configure_notify(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        geometry: Rectangle<i32, Logical>,
        _above: Option<u32>,
    ) {
        window.user_data().insert_if_missing(|| Measured);
        let Some(index) = self.x11_window_index(&window) else {
            return;
        };
        let entry = &mut self.windows[index];
        if entry.override_redirect || (entry.floating && !entry.maximized && !entry.fullscreen) {
            entry.loc = geometry.loc;
            entry.rect = geometry;
            entry.dirty = true;
            self.full_damage = true;
        }
    }

    fn property_notify(&mut self, xwm: XwmId, window: X11Surface, property: WmWindowProperty) {
        self.refresh_x11_meta(xwm, &window, property);
    }

    fn maximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| states.maximized = true);
    }

    fn unmaximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| states.maximized = false);
    }

    fn fullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| {
            states.fullscreen = true;
            states.minimized = false;
        });
    }

    fn unfullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| states.fullscreen = false);
    }

    fn minimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| states.minimized = true);
    }

    fn unminimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        self.set_x11_states(&window, |states| states.minimized = false);
    }

    fn resize_request(
        &mut self,
        _xwm: XwmId,
        _window: X11Surface,
        _button: u32,
        _resize_edge: X11ResizeEdge,
    ) {
    }

    fn move_request(&mut self, _xwm: XwmId, _window: X11Surface, _button: u32) {}

    fn allow_selection_access(&mut self, _xwm: XwmId, _selection: SelectionTarget) -> bool {
        self.focused
            .and_then(|id| self.windows.iter().find(|entry| entry.id == id))
            .is_some_and(|entry| entry.window.is_x11())
    }

    fn send_selection(
        &mut self,
        _xwm: XwmId,
        selection: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
    ) {
        match selection {
            SelectionTarget::Clipboard => {
                if let Err(err) = request_data_device_client_selection(&self.seat, mime_type, fd) {
                    tracing::debug!(?err, "X11 clipboard request failed");
                }
            }
            SelectionTarget::Primary => {
                if let Err(err) = request_primary_client_selection(&self.seat, mime_type, fd) {
                    tracing::debug!(?err, "X11 primary selection request failed");
                }
            }
        }
    }

    fn new_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_types: Vec<String>) {
        match selection {
            SelectionTarget::Clipboard => {
                set_data_device_selection(&self.display_handle, &self.seat, mime_types, ())
            }
            SelectionTarget::Primary => {
                set_primary_selection(&self.display_handle, &self.seat, mime_types, ())
            }
        }
    }

    fn cleared_selection(&mut self, _xwm: XwmId, selection: SelectionTarget) {
        match selection {
            SelectionTarget::Clipboard => {
                clear_data_device_selection(&self.display_handle, &self.seat)
            }
            SelectionTarget::Primary => clear_primary_selection(&self.display_handle, &self.seat),
        }
    }

    fn disconnected(&mut self, _xwm: XwmId) {
        // No destroy notifications arrive after the X server is gone and the
        // surfaces keep reporting themselves alive, so drop them here. `xwm`
        // stays: pending selection transfers may still ask for it.
        tracing::warn!("XWayland connection lost, removing X11 windows");
        self.x_display = None;
        self.xwayland_client = None;
        let surfaces: Vec<X11Surface> = self
            .windows
            .iter()
            .filter_map(|entry| entry.window.x11_surface().cloned())
            .collect();
        for surface in surfaces {
            self.remove_x11_window(&surface);
        }
    }
}

/// Forwarding XwmHandler impl for the calloop state (`App`), because
/// `X11Wm::start_wm` registers its event source on the `App` loop.
impl XwmHandler for App {
    fn xwm_state(&mut self, xwm: XwmId) -> &mut X11Wm {
        self.state.xwm_state(xwm)
    }
    fn new_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.new_window(xwm, window);
    }
    fn new_override_redirect_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.new_override_redirect_window(xwm, window);
    }
    fn map_window_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.map_window_request(xwm, window);
    }
    fn map_window_notify(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.map_window_notify(xwm, window);
    }
    fn mapped_override_redirect_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.mapped_override_redirect_window(xwm, window);
    }
    fn unmapped_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unmapped_window(xwm, window);
    }
    fn destroyed_window(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.destroyed_window(xwm, window);
    }
    fn configure_request(
        &mut self,
        xwm: XwmId,
        window: X11Surface,
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        reorder: Option<Reorder>,
    ) {
        self.state
            .configure_request(xwm, window, x, y, w, h, reorder);
    }
    fn configure_notify(
        &mut self,
        xwm: XwmId,
        window: X11Surface,
        geometry: Rectangle<i32, Logical>,
        above: Option<u32>,
    ) {
        self.state.configure_notify(xwm, window, geometry, above);
    }
    fn property_notify(&mut self, xwm: XwmId, window: X11Surface, property: WmWindowProperty) {
        self.state.property_notify(xwm, window, property);
    }
    fn maximize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.maximize_request(xwm, window);
    }
    fn unmaximize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unmaximize_request(xwm, window);
    }
    fn fullscreen_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.fullscreen_request(xwm, window);
    }
    fn unfullscreen_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unfullscreen_request(xwm, window);
    }
    fn minimize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.minimize_request(xwm, window);
    }
    fn unminimize_request(&mut self, xwm: XwmId, window: X11Surface) {
        self.state.unminimize_request(xwm, window);
    }
    fn resize_request(
        &mut self,
        xwm: XwmId,
        window: X11Surface,
        button: u32,
        resize_edge: X11ResizeEdge,
    ) {
        self.state.resize_request(xwm, window, button, resize_edge);
    }
    fn move_request(&mut self, xwm: XwmId, window: X11Surface, button: u32) {
        self.state.move_request(xwm, window, button);
    }
    fn allow_selection_access(&mut self, xwm: XwmId, selection: SelectionTarget) -> bool {
        self.state.allow_selection_access(xwm, selection)
    }
    fn send_selection(
        &mut self,
        xwm: XwmId,
        selection: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
    ) {
        XwmHandler::send_selection(&mut self.state, xwm, selection, mime_type, fd);
    }
    fn new_selection(&mut self, xwm: XwmId, selection: SelectionTarget, mime_types: Vec<String>) {
        XwmHandler::new_selection(&mut self.state, xwm, selection, mime_types);
    }
    fn cleared_selection(&mut self, xwm: XwmId, selection: SelectionTarget) {
        self.state.cleared_selection(xwm, selection);
    }
    fn disconnected(&mut self, xwm: XwmId) {
        self.state.disconnected(xwm);
    }
}

impl XWaylandShellHandler for App {
    fn xwayland_shell_state(
        &mut self,
    ) -> &mut smithay::wayland::xwayland_shell::XWaylandShellState {
        self.state.xwayland_shell_state()
    }
    fn surface_associated(
        &mut self,
        xwm: XwmId,
        surface: smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
        window: X11Surface,
    ) {
        self.state.surface_associated(xwm, surface, window);
    }
}

/// Update the Wayland→X11 clipboard/primary bridge when a Wayland client
/// changes the selection.
pub fn wayland_selection_changed(
    state: &mut Sora,
    ty: SelectionTarget,
    source: Option<SelectionSource>,
) {
    if let Some(xwm) = state.xwm.as_mut()
        && let Err(err) = xwm.new_selection(ty, source.map(|source| source.mime_types()))
    {
        tracing::debug!(?err, ?ty, "failed to forward selection to XWayland");
    }
}

pub fn send_wayland_selection_to_x11(
    state: &mut Sora,
    ty: SelectionTarget,
    mime_type: String,
    fd: OwnedFd,
) {
    if let Some(handle) = state.xwm_handle.clone()
        && let Some(xwm) = state.xwm.as_mut()
        && let Err(err) = xwm.send_selection(ty, mime_type, fd, handle)
    {
        tracing::debug!(?err, ?ty, "failed to send selection to XWayland");
    }
}

/// Unused marker so `SelectionHandler` methods in `state.rs` can call the
/// bridge helpers without importing this module's internals.
#[allow(dead_code)]
pub fn _selection_source_ty(_: Option<SelectionSource>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_windows_are_measured_with_the_whole_scale() {
        let rect = |x, y, w, h| Rectangle::new((x, y).into(), Size::from((w, h)));
        // 150 x 300 pixels at (30, 60), as smithay reports them.
        let pixels = rect(30, 60, 150, 300);
        assert_eq!(created_geometry(pixels, 1.0), pixels);
        assert_eq!(created_geometry(pixels, 1.5), rect(20, 40, 100, 200));
        assert_eq!(
            created_geometry(rect(15, 30, 75, 150), 2.0),
            rect(15, 30, 75, 150)
        );
        assert_eq!(
            created_geometry(rect(15, 30, 75, 150), 2.5),
            rect(12, 24, 60, 120)
        );
    }
}
