//! zwlr-foreign-toplevel-management-v1 server support (taskbars).
//!
//! sora serves the ext-foreign-toplevel-list variant natively, but shells
//! like Quickshell still speak the wlroots protocol, so both are exposed.
//! Scope: title/app_id/activated/state (maximized/minimized/fullscreen)
//! tracking, closed events and the initial burst (title, app_id, state,
//! done) per manager instance. `activate`, `close` and the state setters
//! are forwarded to the compositor; geometry/size setters are ignored
//! (the tiling layout is compositor-driven).

use std::sync::{Arc, Mutex};

use smithay::reexports::{
    wayland_protocols_wlr::foreign_toplevel::v1::server::{
        zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
        zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
    },
    wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, Weak,
        backend::ClientId,
    },
};

use crate::{layout::WindowId, state::WindowStates};

const MANAGER_VERSION: u32 = 3;

/// Encode state values the way the protocol wants them: the `state` event
/// carries an array of 32-bit values, but wayland-rs marshals arrays as raw
/// bytes with a byte-count header, so each value goes in as little-endian
/// u32 bytes (Qt-style clients divide the byte size by 4 to count elements).
fn state_bytes(states: &[zwlr_foreign_toplevel_handle_v1::State]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(states.len() * 4);
    for state in states {
        buf.extend_from_slice(&(*state as u32).to_le_bytes());
    }
    buf
}

/// Per-toplevel state shared by all client instances of one handle.
#[derive(Debug)]
struct HandleInner {
    window_id: WindowId,
    title: String,
    app_id: String,
    activated: bool,
    maximized: bool,
    minimized: bool,
    fullscreen: bool,
    instances: Vec<Weak<ZwlrForeignToplevelHandleV1>>,
    closed: bool,
}

/// The zwlr `state` event payload for the current flag combination.
fn compute_states(inner: &HandleInner) -> Vec<zwlr_foreign_toplevel_handle_v1::State> {
    use zwlr_foreign_toplevel_handle_v1::State;
    let mut states = Vec::with_capacity(4);
    if inner.maximized {
        states.push(State::Maximized);
    }
    if inner.minimized {
        states.push(State::Minimized);
    }
    if inner.activated {
        states.push(State::Activated);
    }
    if inner.fullscreen {
        states.push(State::Fullscreen);
    }
    states
}

/// A foreign toplevel exposed to taskbar clients.
#[derive(Debug, Clone)]
pub struct ZwlrHandle {
    inner: Arc<Mutex<HandleInner>>,
}

impl ZwlrHandle {
    /// The window this handle belongs to, for activate/close requests.
    pub fn window_id(&self) -> WindowId {
        self.inner.lock().unwrap().window_id
    }

    fn init_instance(&self, toplevel: &ZwlrForeignToplevelHandleV1) {
        let inner = self.inner.lock().unwrap();
        toplevel.title(inner.title.clone());
        toplevel.app_id(inner.app_id.clone());
        toplevel.state(state_bytes(&compute_states(&inner)));
        toplevel.done();
        drop(inner);
        self.inner
            .lock()
            .unwrap()
            .instances
            .push(toplevel.downgrade());
    }

    /// Current window states, for forwarding partial state changes from
    /// taskbar clients.
    pub fn states(&self) -> WindowStates {
        let inner = self.inner.lock().unwrap();
        WindowStates {
            maximized: inner.maximized,
            fullscreen: inner.fullscreen,
            minimized: inner.minimized,
        }
    }

    pub fn send_title(&self, title: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.title == title || inner.closed {
            return;
        }
        inner.title = title.to_string();
        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.title(title.to_string());
                toplevel.done();
            }
        }
    }

    pub fn send_app_id(&self, app_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.app_id == app_id || inner.closed {
            return;
        }
        inner.app_id = app_id.to_string();
        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.app_id(app_id.to_string());
                toplevel.done();
            }
        }
    }

    pub fn send_activated(&self, activated: bool) {
        let mut inner = self.inner.lock().unwrap();
        if inner.activated == activated || inner.closed {
            return;
        }
        inner.activated = activated;
        let state = compute_states(&inner);
        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.state(state_bytes(&state));
                toplevel.done();
            }
        }
    }

    /// Mirror compositor-side window state into the zwlr `state` event.
    pub fn send_states(&self, maximized: bool, minimized: bool, fullscreen: bool) {
        let mut inner = self.inner.lock().unwrap();
        if inner.closed
            || (inner.maximized == maximized
                && inner.minimized == minimized
                && inner.fullscreen == fullscreen)
        {
            return;
        }
        inner.maximized = maximized;
        inner.minimized = minimized;
        inner.fullscreen = fullscreen;
        let state = compute_states(&inner);
        for toplevel in inner.instances.iter() {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.state(state_bytes(&state));
                toplevel.done();
            }
        }
    }

    /// Notify clients that the toplevel is gone.
    pub fn send_closed(&self) {
        let mut inner = self.inner.lock().unwrap();
        if inner.closed {
            return;
        }
        inner.closed = true;
        for toplevel in inner.instances.drain(..) {
            if let Ok(toplevel) = toplevel.upgrade() {
                toplevel.closed();
            }
        }
    }

    fn remove_instance(&self, toplevel: &ZwlrForeignToplevelHandleV1) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(pos) = inner.instances.iter().position(|w| w == toplevel) {
            inner.instances.remove(pos);
        }
    }
}

/// State of the zwlr_foreign_toplevel_manager_v1 global.
#[derive(Debug)]
pub struct ZwlrToplevelState {
    dh: DisplayHandle,
    /// Currently bound manager instances (client, manager).
    instances: Vec<(Client, Weak<ZwlrForeignToplevelManagerV1>)>,
    handles: Vec<ZwlrHandle>,
}

impl ZwlrToplevelState {
    pub fn new<D: ZwlrToplevelHandler>(dh: &DisplayHandle) -> Self {
        dh.create_global::<D, ZwlrForeignToplevelManagerV1, _>(MANAGER_VERSION, ());
        Self {
            dh: dh.clone(),
            instances: Vec::new(),
            handles: Vec::new(),
        }
    }

    /// Create a handle for a mapped toplevel and send it to all bound
    /// managers (including ones that bind after the window mapped).
    pub fn new_handle<D: ZwlrToplevelHandler>(
        &mut self,
        window_id: WindowId,
        title: String,
        app_id: String,
    ) -> ZwlrHandle {
        let handle = ZwlrHandle {
            inner: Arc::new(Mutex::new(HandleInner {
                window_id,
                title,
                app_id,
                activated: false,
                maximized: false,
                minimized: false,
                fullscreen: false,
                instances: Vec::new(),
                closed: false,
            })),
        };
        self.instances.retain(|(client, instance)| {
            let Some(instance) = instance.upgrade().ok() else {
                return false;
            };
            if let Ok(toplevel) = client.create_resource::<ZwlrForeignToplevelHandleV1, _, D>(
                &self.dh,
                instance.version(),
                handle.clone(),
            ) {
                instance.toplevel(&toplevel);
                handle.init_instance(&toplevel);
            }
            true
        });
        self.handles.push(handle.clone());
        handle
    }

    /// Forget a handle (window died); clients were already notified.
    pub fn remove(&mut self, handle: &ZwlrHandle) {
        self.handles
            .retain(|h| !Arc::ptr_eq(&h.inner, &handle.inner));
    }
}

/// Handler trait for the zwlr foreign toplevel manager.
pub trait ZwlrToplevelHandler:
    'static
    + GlobalDispatch<ZwlrForeignToplevelManagerV1, ()>
    + Dispatch<ZwlrForeignToplevelManagerV1, ()>
    + Dispatch<ZwlrForeignToplevelHandleV1, ZwlrHandle>
{
    fn zwlr_toplevel_state(&mut self) -> &mut ZwlrToplevelState;

    /// A taskbar client asked to activate (focus) the window.
    fn zwlr_activate_window(&mut self, window_id: WindowId);

    /// A taskbar client asked to close the window.
    fn zwlr_close_window(&mut self, window_id: WindowId);

    /// A taskbar client asked to change the window state (one of
    /// maximized/minimized/fullscreen); the other flags stay as they are.
    fn zwlr_set_window_states(&mut self, window_id: WindowId, states: WindowStates);
}

impl<D: ZwlrToplevelHandler> GlobalDispatch<ZwlrForeignToplevelManagerV1, (), D>
    for ZwlrToplevelState
{
    fn bind(
        state: &mut D,
        dh: &DisplayHandle,
        client: &Client,
        manager: New<ZwlrForeignToplevelManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, D>,
    ) {
        let instance = data_init.init(manager, ());
        let zwlr = state.zwlr_toplevel_state();
        zwlr.instances.push((client.clone(), instance.downgrade()));
        // Replay windows that mapped before this client connected.
        for handle in &zwlr.handles {
            if let Ok(toplevel) = client.create_resource::<ZwlrForeignToplevelHandleV1, _, D>(
                dh,
                instance.version(),
                handle.clone(),
            ) {
                instance.toplevel(&toplevel);
                handle.init_instance(&toplevel);
            }
        }
    }
}

impl<D: ZwlrToplevelHandler> Dispatch<ZwlrForeignToplevelManagerV1, (), D> for ZwlrToplevelState {
    fn request(
        state: &mut D,
        _client: &Client,
        manager: &ZwlrForeignToplevelManagerV1,
        request: zwlr_foreign_toplevel_manager_v1::Request,
        _data: &(),
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Request::Stop = request {
            manager.finished();
            state
                .zwlr_toplevel_state()
                .instances
                .retain(|(_, w)| w != manager);
        }
    }
}

impl<D: ZwlrToplevelHandler> Dispatch<ZwlrForeignToplevelHandleV1, ZwlrHandle, D>
    for ZwlrToplevelState
{
    fn request(
        state: &mut D,
        _client: &Client,
        _toplevel: &ZwlrForeignToplevelHandleV1,
        request: zwlr_foreign_toplevel_handle_v1::Request,
        data: &ZwlrHandle,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zwlr_foreign_toplevel_handle_v1::Request::Activate { .. } => {
                state.zwlr_activate_window(data.window_id());
            }
            zwlr_foreign_toplevel_handle_v1::Request::Close => {
                state.zwlr_close_window(data.window_id());
            }
            zwlr_foreign_toplevel_handle_v1::Request::Destroy => data.remove_instance(_toplevel),
            // State changes are forwarded to the compositor; geometry and
            // size setters stay ignored (the tiling layout is compositor-driven).
            // Maximizing or fullscreening a minimized window restores it.
            zwlr_foreign_toplevel_handle_v1::Request::SetMaximized => {
                let states = WindowStates {
                    maximized: true,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            zwlr_foreign_toplevel_handle_v1::Request::UnsetMaximized => {
                let states = WindowStates {
                    maximized: false,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            zwlr_foreign_toplevel_handle_v1::Request::SetMinimized => {
                let states = WindowStates {
                    minimized: true,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            zwlr_foreign_toplevel_handle_v1::Request::UnsetMinimized => {
                let states = WindowStates {
                    minimized: false,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            zwlr_foreign_toplevel_handle_v1::Request::SetFullscreen { .. } => {
                let states = WindowStates {
                    fullscreen: true,
                    minimized: false,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            zwlr_foreign_toplevel_handle_v1::Request::UnsetFullscreen => {
                let states = WindowStates {
                    fullscreen: false,
                    ..data.states()
                };
                state.zwlr_set_window_states(data.window_id(), states);
            }
            _ => {}
        }
    }

    fn destroyed(
        _state: &mut D,
        _client: ClientId,
        resource: &ZwlrForeignToplevelHandleV1,
        data: &ZwlrHandle,
    ) {
        data.remove_instance(resource);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zwlr_foreign_toplevel_handle_v1::State;

    fn handle() -> ZwlrHandle {
        ZwlrHandle {
            inner: Arc::new(Mutex::new(HandleInner {
                window_id: 7,
                title: "term".into(),
                app_id: "foot".into(),
                activated: false,
                maximized: false,
                minimized: false,
                fullscreen: false,
                instances: Vec::new(),
                closed: false,
            })),
        }
    }

    #[test]
    fn state_bytes_are_little_endian_u32_values() {
        let bytes = state_bytes(&[State::Maximized, State::Activated]);
        assert_eq!(bytes.len(), 8);
        assert_eq!(&bytes[..4], &(State::Maximized as u32).to_le_bytes());
        assert_eq!(&bytes[4..], &(State::Activated as u32).to_le_bytes());
    }

    #[test]
    fn states_mirror_and_close_freezes_updates() {
        let handle = handle();
        assert_eq!(handle.window_id(), 7);
        assert_eq!(handle.states(), WindowStates::default());
        handle.send_states(true, false, true);
        assert_eq!(
            handle.states(),
            WindowStates {
                maximized: true,
                fullscreen: true,
                minimized: false,
            }
        );
        handle.send_states(false, true, false);
        assert_eq!(
            handle.states(),
            WindowStates {
                maximized: false,
                fullscreen: false,
                minimized: true,
            }
        );
        handle.send_closed();
        handle.send_states(true, true, true);
        assert_eq!(
            handle.states(),
            WindowStates {
                maximized: false,
                fullscreen: false,
                minimized: true,
            }
        );
    }
}
