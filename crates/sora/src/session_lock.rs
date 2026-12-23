//! ext-session-lock-v1: lock ownership, crash handling and locker restart.
//!
//! Once locked, the session stays locked until the client holding the lock
//! asks for `unlock_and_destroy`. A locker that dies leaves a blank (dark red)
//! screen; `lock` (keybind or IPC) then starts a new one, which takes over.

use std::time::{Duration, Instant};

use smithay::{
    input::{keyboard::Layout, pointer::MotionEvent},
    output::Output,
    reexports::{
        wayland_protocols::ext::session_lock::v1::server::{
            ext_session_lock_manager_v1::ExtSessionLockManagerV1,
            ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
            ext_session_lock_v1::{ExtSessionLockV1, Request},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, Resource, backend::ClientId,
            delegate_dispatch, delegate_global_dispatch, protocol::wl_output::WlOutput,
        },
    },
    utils::Size,
    wayland::session_lock::{
        ExtLockSurfaceUserData, LockSurface, SessionLockHandler, SessionLockManagerGlobalData,
        SessionLockManagerState, SessionLockState, SessionLocker,
    },
};

use crate::state::{FocusTarget, Sora};

/// Ignore repeated start requests while a locker is still connecting.
const LOCKER_START_GRACE: Duration = Duration::from_secs(1);

/// Lock ownership bookkeeping.
#[derive(Default)]
pub struct LockControl {
    /// The lock object that locked the session. `None` while locked means the
    /// locker died.
    holder: Option<ExtSessionLockV1>,
    /// Whether the request being dispatched comes from `holder`.
    from_holder: bool,
    last_start: Option<Instant>,
    /// Keyboard layout from before the lock, restored on unlock.
    layout: Option<Layout>,
}

impl Sora {
    /// The session is locked but nobody is left to unlock it.
    pub fn locker_lost(&self) -> bool {
        self.locked && self.lock_control.holder.is_none()
    }

    /// Starts the configured locker: locks an unlocked session or replaces a
    /// dead locker. Never unlocks anything and never runs a second locker
    /// next to a live one.
    pub fn start_locker(&mut self) -> Result<(), &'static str> {
        if self.locked && !self.locker_lost() {
            return Err("already locked");
        }
        if self
            .lock_control
            .last_start
            .is_some_and(|at| at.elapsed() < LOCKER_START_GRACE)
        {
            return Err("locker is already starting");
        }
        let command = self.config.lock_command.clone();
        if command.trim().is_empty() {
            return Err("no [lock] command configured");
        }
        self.lock_control.last_start = Some(Instant::now());
        tracing::info!(command, restart = self.locked, "starting locker");
        crate::input::spawn_command(&command, &self.wayland_display, self.x_display);
        Ok(())
    }

    /// Takes keyboard and pointer away from every client.
    pub(crate) fn release_input(&mut self) {
        self.end_drag();
        self.dismiss_popup_grab();
        self.touch_cancel();
        self.switcher_cancel();
        self.overview = None;
        self.cancel_gesture();
        let serial = self.next_serial();
        let keyboard = self.keyboard.clone();
        if keyboard.is_grabbed() {
            keyboard.unset_grab(self);
        }
        keyboard.set_focus(self, None, serial);
        if let Some(pointer) = self.seat.get_pointer() {
            if pointer.is_grabbed() {
                pointer.unset_grab(self, serial, 0);
            }
            let event = MotionEvent {
                location: self.pointer_pos,
                serial,
                time: 0,
            };
            self.last_pointer_focus = None;
            pointer.motion(self, None, &event);
            pointer.frame(self);
        }
    }
}

impl SessionLockHandler for Sora {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.session_lock
    }

    fn lock(&mut self, confirmation: SessionLocker) {
        if self.locked && !self.locker_lost() {
            // Dropping the confirmation notifies the client about the failure.
            return;
        }
        tracing::info!(takeover = self.locked, "session locked");
        self.lock_control.holder = Some(confirmation.ext_session_lock().clone());
        self.locked = true;
        self.each_screen(|state| state.lock_surfaces.clear());
        self.release_input();
        // Passwords are typed in the first layout; a locker that comes up in
        // e.g. Cyrillic rejects the right password. Switching still works.
        let previous = self.set_keyboard_layout(Layout(0));
        self.lock_control.layout.get_or_insert(previous);
        self.full_damage = true;
        confirmation.lock();
    }

    fn unlock(&mut self) {
        // smithay calls this for *any* lock object, even one whose lock
        // request was denied (it only posts an error to that client).
        if !self.locked || !self.lock_control.from_holder {
            return;
        }
        self.locked = false;
        if let Some(layout) = std::mem::take(&mut self.lock_control).layout {
            self.set_keyboard_layout(layout);
        }
        self.each_screen(|state| state.lock_surfaces.clear());
        // Restore keyboard focus to the active workspace's window (the lock
        // surface held it while locked).
        let serial = self.next_serial();
        let target = self
            .focused_window()
            .or_else(|| self.focus_order(self.active_workspace).into_iter().next());
        if let Some(id) = target
            && let Some(index) = self.windows.iter().position(|entry| entry.id == id)
        {
            self.focus_window(index, serial);
        } else {
            self.clear_focus(serial);
        }
        tracing::info!("session unlocked");
        self.full_damage = true;
    }

    fn new_surface(&mut self, surface: LockSurface, output: WlOutput) {
        if !self.lock_control.from_holder {
            // A denied locker may still create surfaces; they stay invisible.
            return;
        }
        tracing::info!("lock surface mapped");
        let output = Output::from_resource(&output).unwrap_or_else(|| self.output.clone());
        // The lock screen covers the whole output: tell the client its size
        // before smithay's bind-time configure goes out (send_configure is a
        // no-op until the server sets a pending size, and a client that
        // commits without ever seeing a configure violates the protocol).
        self.on_output(&output, |state| {
            let size = state.output_size;
            surface.with_pending_state(|state| {
                state.size = Some(Size::from((size.w.max(0) as u32, size.h.max(0) as u32)))
            });
            state.lock_surfaces.push(surface.clone());
        });
        // Route keyboard input to the lock screen while locked.
        let keyboard = self.keyboard.clone();
        let owned = self.lock_surface();
        let serial = self.next_serial();
        keyboard.set_focus(self, owned.map(FocusTarget::Surface), serial);
        self.full_damage = true;
    }
}

// Same as `delegate_session_lock!`, except that requests on the lock object
// itself are routed through the ownership check below.
delegate_global_dispatch!(Sora: [ExtSessionLockManagerV1: SessionLockManagerGlobalData] => SessionLockManagerState);
delegate_dispatch!(Sora: [ExtSessionLockManagerV1: ()] => SessionLockManagerState);
delegate_dispatch!(Sora: [ExtSessionLockSurfaceV1: ExtLockSurfaceUserData] => SessionLockManagerState);

impl Dispatch<ExtSessionLockV1, SessionLockState> for Sora {
    fn request(
        state: &mut Self,
        client: &Client,
        lock: &ExtSessionLockV1,
        request: Request,
        data: &SessionLockState,
        dh: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        state.lock_control.from_holder = state.lock_control.holder.as_ref() == Some(lock);
        <SessionLockManagerState as Dispatch<ExtSessionLockV1, SessionLockState, Self>>::request(
            state, client, lock, request, data, dh, data_init,
        );
        state.lock_control.from_holder = false;
    }

    fn destroyed(
        state: &mut Self,
        _client: ClientId,
        lock: &ExtSessionLockV1,
        _data: &SessionLockState,
    ) {
        if state.lock_control.holder.as_ref().map(Resource::id) != Some(lock.id()) {
            return;
        }
        // A regular unlock already cleared the holder.
        tracing::warn!("locker died; session stays locked until a new locker takes over");
        state.lock_control.holder = None;
        state.lock_control.last_start = None;
        state.each_screen(|state| state.lock_surfaces.clear());
        state.release_input();
        state.full_damage = true;
    }
}

#[cfg(test)]
mod tests {
    use crate::{state::ClientState, test_support::TestServer};
    use std::{os::unix::net::UnixStream, sync::Arc};
    use wayland_client::{
        Connection, EventQueue, QueueHandle, delegate_noop,
        protocol::{wl_compositor, wl_keyboard, wl_output, wl_registry, wl_seat, wl_surface},
    };
    use wayland_protocols::ext::session_lock::v1::client::{
        ext_session_lock_manager_v1::ExtSessionLockManagerV1 as Manager,
        ext_session_lock_surface_v1::{self, ExtSessionLockSurfaceV1 as Surface},
        ext_session_lock_v1::{self, ExtSessionLockV1 as Lock},
    };

    #[derive(Default)]
    struct Data {
        manager: Option<Manager>,
        compositor: Option<wl_compositor::WlCompositor>,
        output: Option<wl_output::WlOutput>,
        /// Layout index from the last `wl_keyboard.modifiers`.
        layout: Option<u32>,
        locked: bool,
        finished: bool,
    }

    impl wayland_client::Dispatch<wl_registry::WlRegistry, ()> for Data {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name, interface, ..
            } = event
            {
                match interface.as_str() {
                    "ext_session_lock_manager_v1" => {
                        state.manager = Some(registry.bind(name, 1, qh, ()))
                    }
                    "wl_compositor" => state.compositor = Some(registry.bind(name, 4, qh, ())),
                    "wl_output" => state.output = Some(registry.bind(name, 1, qh, ())),
                    "wl_seat" => {
                        let seat: wl_seat::WlSeat = registry.bind(name, 5, qh, ());
                        seat.get_keyboard(qh, ());
                    }
                    _ => {}
                }
            }
        }
    }
    impl wayland_client::Dispatch<Lock, ()> for Data {
        fn event(
            state: &mut Self,
            _: &Lock,
            event: ext_session_lock_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                ext_session_lock_v1::Event::Locked => state.locked = true,
                ext_session_lock_v1::Event::Finished => state.finished = true,
                _ => {}
            }
        }
    }
    impl wayland_client::Dispatch<Surface, ()> for Data {
        fn event(
            _: &mut Self,
            surface: &Surface,
            event: ext_session_lock_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let ext_session_lock_surface_v1::Event::Configure { serial, .. } = event {
                surface.ack_configure(serial);
            }
        }
    }
    impl wayland_client::Dispatch<wl_keyboard::WlKeyboard, ()> for Data {
        fn event(
            state: &mut Self,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_keyboard::Event::Modifiers { group, .. } = event {
                state.layout = Some(group);
            }
        }
    }
    delegate_noop!(Data: ignore Manager);
    delegate_noop!(Data: ignore wl_seat::WlSeat);
    delegate_noop!(Data: ignore wl_compositor::WlCompositor);
    delegate_noop!(Data: ignore wl_output::WlOutput);
    delegate_noop!(Data: ignore wl_surface::WlSurface);

    /// Dropping it closes the connection, exactly like a crash.
    struct Locker {
        conn: Connection,
        queue: EventQueue<Data>,
        data: Data,
        lock: Option<Lock>,
    }

    impl Locker {
        fn connect(server: &mut TestServer) -> Self {
            let (server_end, client_end) = UnixStream::pair().unwrap();
            server
                .display
                .handle()
                .insert_client(server_end, Arc::new(ClientState::default()))
                .unwrap();
            let conn = Connection::from_socket(client_end).unwrap();
            let queue = conn.new_event_queue();
            conn.display().get_registry(&queue.handle(), ());
            let mut locker = Self {
                conn,
                queue,
                data: Data::default(),
                lock: None,
            };
            locker.sync(server);
            locker
        }

        fn sync(&mut self, server: &mut TestServer) {
            for _ in 0..3 {
                let _ = self.conn.flush();
                server.pump();
                if let Some(guard) = self.conn.prepare_read() {
                    let _ = guard.read();
                }
                let _ = self.queue.dispatch_pending(&mut self.data);
            }
        }

        fn lock(&mut self, server: &mut TestServer, with_surface: bool) {
            let qh = self.queue.handle();
            let lock = self.data.manager.as_ref().unwrap().lock(&qh, ());
            if with_surface {
                let surface = self
                    .data
                    .compositor
                    .as_ref()
                    .unwrap()
                    .create_surface(&qh, ());
                lock.get_lock_surface(&surface, self.data.output.as_ref().unwrap(), &qh, ());
            }
            self.lock = Some(lock);
            self.sync(server);
        }

        fn unlock(&mut self, server: &mut TestServer) {
            self.lock.take().unwrap().unlock_and_destroy();
            self.sync(server);
        }
    }

    #[test]
    fn dead_locker_keeps_session_locked_until_a_new_one_unlocks() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        let keyboard = server.state.keyboard.clone();
        assert!(keyboard.current_focus().is_some());

        let mut first = Locker::connect(&mut server);
        first.lock(&mut server, true);
        assert!(first.data.locked && server.state.locked);
        assert_eq!(server.state.lock_surfaces.len(), 1);
        assert!(keyboard.current_focus().is_some());
        assert_eq!(server.state.start_locker(), Err("already locked"));

        drop(first);
        // A program that another test is just starting may hold a copy of the
        // connection for a moment.
        for _ in 0..1000 {
            server.pump();
            if server.state.locker_lost() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(server.state.locked, "a crash must not unlock the session");
        assert!(server.state.locker_lost());
        assert!(server.state.lock_surfaces.is_empty());
        assert!(keyboard.current_focus().is_none());

        let mut second = Locker::connect(&mut server);
        second.lock(&mut server, true);
        assert!(second.data.locked, "a new locker takes over");
        assert!(!server.state.locker_lost());
        second.unlock(&mut server);
        assert!(!server.state.locked);
        assert!(keyboard.current_focus().is_some());
    }

    #[test]
    fn locking_takes_input_away_before_the_lock_surface_exists() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        let mut locker = Locker::connect(&mut server);
        locker.lock(&mut server, false);
        assert!(server.state.locked);
        assert!(server.state.keyboard.current_focus().is_none());
    }

    #[test]
    fn denied_client_can_neither_unlock_nor_cover_the_lock_screen() {
        let mut server = TestServer::new();
        let mut owner = Locker::connect(&mut server);
        owner.lock(&mut server, true);

        let mut intruder = Locker::connect(&mut server);
        intruder.lock(&mut server, true);
        assert!(intruder.data.finished && !intruder.data.locked);
        assert_eq!(server.state.lock_surfaces.len(), 1);
        intruder.unlock(&mut server);
        assert!(server.state.locked, "a denied client unlocked the session");
        assert!(!server.state.locker_lost());

        owner.unlock(&mut server);
        assert!(!server.state.locked);
    }

    #[test]
    fn password_is_typed_in_the_first_layout_and_the_old_one_comes_back() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        let state = &mut server.state;
        state.config.input.keyboard.layout = "us,ua,ru".to_string();
        let keyboard = state.keyboard.clone();
        let config = smithay::input::keyboard::XkbConfig {
            layout: "us,ua,ru",
            ..Default::default()
        };
        keyboard.set_xkb_config(state, config).unwrap();
        state.next_keyboard_layout();
        assert!(state.keyboard_line.contains("layout=ua"));

        let mut first = Locker::connect(&mut server);
        first.lock(&mut server, true);
        assert_eq!(first.data.layout, Some(0), "locker started in ua");
        assert!(server.state.keyboard_line.contains("layout=us"));

        // Switching still works on the lock screen.
        server.state.next_keyboard_layout();
        first.sync(&mut server);
        assert_eq!(first.data.layout, Some(1));
        server.state.next_keyboard_layout();

        // A replacement locker starts in the first layout as well and does not
        // forget the layout from before the lock.
        drop(first);
        server.pump();
        let mut second = Locker::connect(&mut server);
        second.lock(&mut server, true);
        assert_eq!(second.data.layout, Some(0));
        second.unlock(&mut server);
        assert!(!server.state.locked);
        assert!(server.state.keyboard_line.contains("layout=ua"));
    }

    #[test]
    fn locker_start_is_debounced_and_needs_a_command() {
        let mut server = TestServer::new();
        server.state.config.lock_command = String::new();
        assert!(server.state.start_locker().is_err());
        server.state.config.lock_command = "true".to_string();
        assert_eq!(server.state.start_locker(), Ok(()));
        assert_eq!(
            server.state.start_locker(),
            Err("locker is already starting")
        );
    }
}
