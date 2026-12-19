//! sora — a tiling Wayland compositor.
//!
//! M0 skeleton: nested (winit) backend, Wayland event loop, client accept and
//! frame clear with a clean exit when the window closes. Surface rendering,
//! input routing and tiling arrive in M1/M2.

use std::{os::unix::io::OwnedFd, sync::Arc};

use smithay::{
    backend::{
        renderer::{
            Color32F, Frame, Renderer, gles::GlesRenderer, utils::on_commit_buffer_handler,
        },
        winit::{self, WinitEvent},
    },
    delegate_compositor, delegate_data_device, delegate_seat, delegate_shm, delegate_xdg_shell,
    input::{Seat, SeatHandler, SeatState, keyboard::KeyboardHandle},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            Client, Display, ListeningSocket,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer, wl_seat, wl_surface::WlSurface},
        },
        winit::platform::pump_events::PumpStatus,
    },
    utils::{Rectangle, Serial, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        selection::{
            SelectionHandler,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
            },
        },
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
        },
        shm::{ShmHandler, ShmState},
    },
};

/// Global compositor state.
// `seat` and `keyboard` are stored for input routing, which arrives in M1.
#[allow(dead_code)]
struct Sora {
    compositor_state: CompositorState,
    xdg_shell_state: XdgShellState,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    seat: Seat<Self>,
    keyboard: KeyboardHandle<Self>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let mut display: Display<Sora> = Display::new()?;
    let dh = display.handle();

    let compositor_state = CompositorState::new::<Sora>(&dh);
    let shm_state = ShmState::new::<Sora>(&dh, vec![]);
    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "sora");
    let keyboard = seat.add_keyboard(Default::default(), 200, 200)?;

    let mut state = Sora {
        compositor_state,
        xdg_shell_state: XdgShellState::new::<Sora>(&dh),
        shm_state,
        seat_state,
        data_device_state: DataDeviceState::new::<Sora>(&dh),
        seat,
        keyboard,
    };

    let listener = ListeningSocket::bind_auto("sora", 0..10)?;
    tracing::info!(
        socket = ?listener.socket_name(),
        "sora listening for Wayland clients"
    );

    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;
    let mut clients: Vec<Client> = Vec::new();

    loop {
        let status = winit.dispatch_new_events(|event| match event {
            // Input routing and window resize handling arrive in M1.
            WinitEvent::Input(_) | WinitEvent::Resized { .. } => {}
            _ => {}
        });
        match status {
            PumpStatus::Continue => {}
            PumpStatus::Exit(_) => {
                tracing::info!("window closed, shutting down");
                return Ok(());
            }
        }

        let size = backend.window_size();
        let damage = Rectangle::from_size(size);
        {
            let (renderer, mut framebuffer) = backend.bind()?;
            let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
            frame.clear(Color32F::new(0.1, 0.0, 0.0, 1.0), &[damage])?;
            // The nested compositor handles presentation sync for us, so the
            // fence is intentionally ignored here (M1+ will await it on DRM).
            let _ = frame.finish()?;

            if let Some(stream) = listener.accept()? {
                let client = display
                    .handle()
                    .insert_client(stream, Arc::new(ClientState::default()))?;
                clients.push(client);
            }

            display.dispatch_clients(&mut state)?;
            display.flush_clients()?;
        }

        // All client events must be dispatched and flushed before submitting,
        // because submitting may block.
        backend.submit(Some(&[damage]))?;
    }
}

impl BufferHandler for Sora {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl XdgShellHandler for Sora {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {
        // Popups arrive with surface rendering in M1.
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {
        // Popups arrive with surface rendering in M1.
    }

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
        // Popups arrive with surface rendering in M1.
    }
}

impl SelectionHandler for Sora {
    type SelectionUserData = ();
}

impl DataDeviceHandler for Sora {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for Sora {}

impl ServerDndGrabHandler for Sora {
    fn send(&mut self, _mime_type: String, _fd: OwnedFd, _seat: Seat<Self>) {}
}

impl CompositorHandler for Sora {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client
            .get_data::<ClientState>()
            .expect("client without state")
            .compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
    }
}

impl ShmHandler for Sora {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for Sora {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {
        // Focus handling arrives in M1.
    }

    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

#[derive(Default)]
struct ClientState {
    compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, client_id: ClientId) {
        tracing::info!(?client_id, "client initialized");
    }

    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        tracing::info!(?client_id, ?reason, "client disconnected");
    }
}

// Macros used to delegate protocol handling to types in the app state.
delegate_xdg_shell!(Sora);
delegate_compositor!(Sora);
delegate_shm!(Sora);
delegate_seat!(Sora);
delegate_data_device!(Sora);
