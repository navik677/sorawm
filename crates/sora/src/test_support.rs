//! Shared test harness: a real (headless) Wayland display + Sora state and a
//! wayland-client driver thread connected through a UnixStream pair.

use std::{
    os::{fd::AsFd, unix::net::UnixStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface, wl_touch,
    },
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1,
    zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_popup, xdg_positioner, xdg_surface, xdg_toplevel, xdg_wm_base,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
};

use crate::{
    state::{ClientState, Sora},
    zwlr_toplevel::ZwlrToplevelState,
};
use smithay::{
    desktop::PopupManager,
    input::SeatState,
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::wayland_server::{Client, Display},
    utils::Size,
    wayland::{
        compositor::CompositorState,
        foreign_toplevel_list::ForeignToplevelListState,
        selection::data_device::DataDeviceState,
        session_lock::SessionLockManagerState,
        shell::{wlr_layer::WlrLayerShellState, xdg::XdgShellState},
        shm::ShmState,
    },
};

/// Pointer events observed by the test client.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PointerEvent {
    Enter {
        x: f64,
        y: f64,
    },
    Motion {
        x: f64,
        y: f64,
    },
    Button {
        button: u32,
        state: wl_pointer::ButtonState,
    },
    Axis {
        axis: wl_pointer::Axis,
        value: f64,
    },
    AxisStop {
        axis: wl_pointer::Axis,
    },
    Frame,
}

/// Touch events observed by the test client.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TouchEvent {
    Down { id: i32, x: f64, y: f64 },
    Motion { id: i32, x: f64, y: f64 },
    Up { id: i32 },
    Frame,
    Cancel,
}

#[derive(Default)]
struct ClientData {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    layer_shell: Option<ZwlrLayerShellV1>,
    inhibit: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    surfaces: Vec<wl_surface::WlSurface>,
    xdg_surfaces: Vec<xdg_surface::XdgSurface>,
    toplevels: Vec<xdg_toplevel::XdgToplevel>,
    layers: Vec<ZwlrLayerSurfaceV1>,
    layer_surfaces: Vec<wl_surface::WlSurface>,
    pools: Vec<wl_shm_pool::WlShmPool>,
    buffers: Vec<wl_buffer::WlBuffer>,
    pointer_events: Arc<Mutex<Vec<PointerEvent>>>,
    touch: Option<wl_touch::WlTouch>,
    touch_events: Arc<Mutex<Vec<TouchEvent>>>,
    popups: Vec<(
        xdg_popup::XdgPopup,
        xdg_surface::XdgSurface,
        wl_surface::WlSurface,
    )>,
    /// Number of `wl_surface.frame` callbacks that fired.
    frames_done: Arc<AtomicU64>,
}

impl Dispatch<wl_callback::WlCallback, ()> for ClientData {
    fn event(
        state: &mut Self,
        _proxy: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.frames_done.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Dispatch<xdg_positioner::XdgPositioner, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &xdg_positioner::XdgPositioner,
        _event: xdg_positioner::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_popup::XdgPopup, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &xdg_popup::XdgPopup,
        _event: xdg_popup::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for ClientData {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(6),
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(2), qh, ()));
                }
                "wl_seat" => {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(8), qh, ());
                    let pointer = seat.get_pointer(qh, ());
                    state.seat = Some(seat);
                    state.pointer = Some(pointer);
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(2),
                        qh,
                        (),
                    ));
                }
                "zwp_keyboard_shortcuts_inhibit_manager_v1" => {
                    state.inhibit = Some(registry.bind(name, 1, qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell =
                        Some(registry.bind::<ZwlrLayerShellV1, _, _>(name, version.min(4), qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: <wl_compositor::WlCompositor as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm::WlShm,
        _event: <wl_shm::WlShm as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm_pool::WlShmPool,
        _event: <wl_shm_pool::WlShmPool as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &wl_buffer::WlBuffer,
        _event: <wl_buffer::WlBuffer as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ClientData {
    fn event(
        state: &mut Self,
        proxy: &wl_seat::WlSeat,
        event: <wl_seat::WlSeat as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event
            && let Ok(capabilities) = capabilities.into_result()
        {
            let touch = capabilities.contains(wl_seat::Capability::Touch);
            if touch && state.touch.is_none() {
                state.touch = Some(proxy.get_touch(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for ClientData {
    fn event(
        state: &mut Self,
        _proxy: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let event = match event {
            wl_touch::Event::Down { id, x, y, .. } => TouchEvent::Down { id, x, y },
            wl_touch::Event::Motion { id, x, y, .. } => TouchEvent::Motion { id, x, y },
            wl_touch::Event::Up { id, .. } => TouchEvent::Up { id },
            wl_touch::Event::Frame => TouchEvent::Frame,
            wl_touch::Event::Cancel => TouchEvent::Cancel,
            _ => return,
        };
        state.touch_events.lock().unwrap().push(event);
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for ClientData {
    fn event(
        state: &mut Self,
        _proxy: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let event = match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => PointerEvent::Enter {
                x: surface_x,
                y: surface_y,
            },
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => PointerEvent::Motion {
                x: surface_x,
                y: surface_y,
            },
            wl_pointer::Event::Button { button, state, .. } => {
                let Ok(state) = state.into_result() else {
                    return;
                };
                PointerEvent::Button { button, state }
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                let Ok(axis) = axis.into_result() else {
                    return;
                };
                PointerEvent::Axis { axis, value }
            }
            wl_pointer::Event::AxisStop { axis, .. } => {
                let Ok(axis) = axis.into_result() else {
                    return;
                };
                PointerEvent::AxisStop { axis }
            }
            wl_pointer::Event::Frame => PointerEvent::Frame,
            _ => return,
        };
        state.pointer_events.lock().unwrap().push(event);
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for ClientData {
    fn event(
        _state: &mut Self,
        proxy: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            proxy.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for ClientData {
    fn event(
        _state: &mut Self,
        proxy: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial, .. } = event {
            proxy.ack_configure(serial);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &xdg_toplevel::XdgToplevel,
        _event: xdg_toplevel::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for ClientData {
    fn event(
        _state: &mut Self,
        proxy: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
            proxy.ack_configure(serial);
        }
    }
}

impl Dispatch<ZwpKeyboardShortcutsInhibitManagerV1, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpKeyboardShortcutsInhibitManagerV1,
        _event: <ZwpKeyboardShortcutsInhibitManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpKeyboardShortcutsInhibitorV1, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpKeyboardShortcutsInhibitorV1,
        _event: <ZwpKeyboardShortcutsInhibitorV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrLayerShellV1, ()> for ClientData {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrLayerShellV1,
        _event: zwlr_layer_shell_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

pub(crate) enum Command {
    Toplevel {
        title: String,
        app_id: String,
    },
    ToplevelBuffered {
        title: String,
        app_id: String,
        width: i32,
        height: i32,
    },
    /// `xdg_surface.set_window_geometry` + commit on the last toplevel.
    WindowGeometry {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    /// Maps a popup on the last toplevel and requests a frame callback.
    Popup {
        /// As a menu, which takes all input.
        grab: bool,
    },
    /// A toplevel that has only one size.
    FixedToplevel {
        width: i32,
        height: i32,
    },
    /// All keys for the last toplevel.
    InhibitShortcuts,
    DestroyLastPopup,
    DestroyLastToplevel,
    DestroyLastLayer,
    /// Destroys the role object, then commits a null buffer.
    UnmapLastLayer,
    Layer {
        height: i32,
        exclusive: i32,
        bottom: bool,
    },
    /// Attach a buffer of this size to the last layer surface.
    DrawLastLayer {
        width: i32,
        height: i32,
    },
    /// Roundtrip the client connection so it drains pending server events.
    Pump,
    Quit,
}

/// Headless compositor state plus a connected test client.
pub(crate) struct TestServer {
    pub display: Display<Sora>,
    pub state: Sora,
    commands: mpsc::Sender<Command>,
    replies: mpsc::Receiver<()>,
    client: Option<thread::JoinHandle<()>>,
    pointer_events: Arc<Mutex<Vec<PointerEvent>>>,
    touch_events: Arc<Mutex<Vec<TouchEvent>>>,
    pub frames_done: Arc<AtomicU64>,
}

static BUFFER_SEQ: AtomicU64 = AtomicU64::new(0);

impl TestServer {
    pub(crate) fn new() -> Self {
        let display: Display<Sora> = Display::new().unwrap();
        let dh = display.handle();
        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&dh, "test");
        let keyboard = seat.add_keyboard(Default::default(), 200, 200).unwrap();
        let _pointer = seat.add_pointer();
        let output = Output::new(
            "TEST-0".to_string(),
            PhysicalProperties {
                size: (300, 200).into(),
                subpixel: Subpixel::Unknown,
                make: "test".to_string(),
                model: "test".to_string(),
            },
        );
        let mode = Mode {
            size: (1000, 800).into(),
            refresh: 60_000,
        };
        output.change_current_state(Some(mode), None, Some(Scale::Integer(1)), None);
        output.set_preferred(mode);
        let output_globals = vec![(output.clone(), output.create_global::<Sora>(&dh))];

        let display_handle = dh.clone();
        let primary_selection_state =
            smithay::wayland::selection::primary_selection::PrimarySelectionState::new::<Sora>(&dh);
        let wlr_data_control_state =
            smithay::wayland::selection::wlr_data_control::DataControlState::new::<Sora, _>(
                &dh,
                Some(&primary_selection_state),
                |_| true,
            );
        let ext_data_control_state =
            smithay::wayland::selection::ext_data_control::DataControlState::new::<Sora, _>(
                &dh,
                Some(&primary_selection_state),
                |_| true,
            );
        let xdg_activation_state =
            smithay::wayland::xdg_activation::XdgActivationState::new::<Sora>(&dh);
        let fractional_scale_state =
            smithay::wayland::fractional_scale::FractionalScaleManagerState::new::<Sora>(&dh);
        let viewporter_state = smithay::wayland::viewporter::ViewporterState::new::<Sora>(&dh);
        let xwayland_shell_state =
            smithay::wayland::xwayland_shell::XWaylandShellState::new::<Sora>(&dh);

        let state = Sora {
            compositor_state: CompositorState::new::<Sora>(&dh),
            xdg_shell_state: XdgShellState::new::<Sora>(&dh),
            xdg_decoration_state: smithay::wayland::shell::xdg::decoration::XdgDecorationState::new::<
                Sora,
            >(&dh),
            layer_shell: WlrLayerShellState::new::<Sora>(&dh),
            foreign_toplevel: ForeignToplevelListState::new::<Sora>(&dh),
            zwlr_toplevel: ZwlrToplevelState::new::<Sora>(&dh),
            idle_inhibitors: Vec::new(),
            session_lock: SessionLockManagerState::new::<Sora, _>(&dh, |_client: &Client| true),
            lock_surfaces: Vec::new(),
            locked: false,
            lock_control: Default::default(),
            pending_vt: None,
            nested: false,
            group_mods: 0,
            key_repeat: None,
            last_wheel_bind: None,
            special_return: None,
            output,
            shm_state: ShmState::new::<Sora>(&dh, vec![]),
            dmabuf_state: smithay::wayland::dmabuf::DmabufState::new(),
            dmabuf_global: None,
            dmabuf_node: None,
            dmabuf_formats: None,
            solid_cache: std::collections::HashMap::new(),
            cursor_status: smithay::input::pointer::CursorImageStatus::default_named(),
            cursor_cache: std::collections::HashMap::new(),
            seat_state,
            data_device_state: DataDeviceState::new::<Sora>(&dh),
            display_handle,
            primary_selection_state,
            wlr_data_control_state,
            ext_data_control_state,
            xdg_activation_state,
            fractional_scale_state,
            viewporter_state,
            screencopy: crate::screencopy::ScreencopyState::new(&dh),
            idle: Default::default(),
            game_mode: false,
            night: Default::default(),
            idle_notify: crate::idle_notify::IdleNotifyState::new(&dh),
            shortcuts_inhibit:
                smithay::wayland::keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitState::new::<
                    Sora,
                >(&dh),
            cursor_shape_state: smithay::wayland::cursor_shape::CursorShapeManagerState::new::<Sora>(
                &dh,
            ),
            xwayland_shell_state,
            xwm: None,
            xwm_handle: None,
            xwayland_client: None,
            x_display: None,
            render_resources: None,
            render_fallback_logged: false,
            seat,
            keyboard,
            windows: Vec::new(),
            layouts: vec![
                crate::layout::Layout::new(),
                crate::layout::Layout::new(),
                crate::layout::Layout::new(),
            ],
            active_workspace: 0,
            focused: None,
            workspace_focus: vec![None, None, None],
            next_window_id: 0,
            layout_dirty: true,
            layout_held: false,
            held_mods: 0,
            config: crate::config::default_config(),
            wayland_display: String::new(),
            should_exit: false,
            output_size: Size::from((1000, 800)),
            screens: Vec::new(),
            pointer_damage: false,
            output_globals,
            popup_manager: PopupManager::default(),
            pointer_hidden: false,
            touch_points: Default::default(),
            overview_touch: None,
            touch_screens: 0,
            switcher: None,
            overview: None,
            zoom: None,
            gesture: None,
            focus_history: Vec::new(),
            pointer_pos: smithay::utils::Point::from((0.0, 0.0)),
            last_pointer_focus: None,
            last_tiling_zone: Some(smithay::utils::Rectangle::from_size(Size::from((
                1000, 800,
            )))),
            drag: None,
            swallowed_buttons: Vec::new(),
            popup_grab: None,
            ws_anim: None,
            closing: Vec::new(),
            layer_fx: Vec::new(),
            closing_layers: Vec::new(),
            keyboard_line: String::new(),
            full_damage: true,
            serial: 0,
        };

        let (server_stream, client_stream) = UnixStream::pair().unwrap();
        server_stream.set_nonblocking(true).unwrap();
        display
            .handle()
            .insert_client(server_stream, Arc::new(ClientState::default()))
            .unwrap();
        let (commands, command_rx) = mpsc::channel::<Command>();
        let (reply_tx, replies) = mpsc::channel::<()>();
        let pointer_events = Arc::new(Mutex::new(Vec::new()));
        let client_events = Arc::clone(&pointer_events);
        let touch_events = Arc::new(Mutex::new(Vec::new()));
        let client_touches = Arc::clone(&touch_events);
        let frames_done = Arc::new(AtomicU64::new(0));
        let client_frames = Arc::clone(&frames_done);
        let client = thread::spawn(move || {
            let conn = Connection::from_socket(client_stream).unwrap();
            let mut event_queue = conn.new_event_queue::<ClientData>();
            let qh = event_queue.handle();
            let _registry = conn.display().get_registry(&qh, ());
            let mut data = ClientData {
                pointer_events: client_events,
                touch_events: client_touches,
                frames_done: client_frames,
                ..ClientData::default()
            };
            event_queue.roundtrip(&mut data).unwrap();
            while let Ok(command) = command_rx.recv() {
                match command {
                    Command::Toplevel { title, app_id } => {
                        if let (Some(compositor), Some(wm_base)) =
                            (data.compositor.as_ref(), data.wm_base.as_ref())
                        {
                            let surface = compositor.create_surface(&qh, ());
                            let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
                            let toplevel = xdg_surface.get_toplevel(&qh, ());
                            toplevel.set_title(title);
                            toplevel.set_app_id(app_id);
                            surface.commit();
                            data.surfaces.push(surface);
                            data.xdg_surfaces.push(xdg_surface);
                            data.toplevels.push(toplevel);
                        }
                    }
                    Command::FixedToplevel { width, height } => {
                        if let (Some(compositor), Some(wm_base)) =
                            (data.compositor.as_ref(), data.wm_base.as_ref())
                        {
                            let surface = compositor.create_surface(&qh, ());
                            let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
                            let toplevel = xdg_surface.get_toplevel(&qh, ());
                            toplevel.set_min_size(width, height);
                            toplevel.set_max_size(width, height);
                            surface.commit();
                            data.surfaces.push(surface);
                            data.xdg_surfaces.push(xdg_surface);
                            data.toplevels.push(toplevel);
                        }
                    }
                    Command::InhibitShortcuts => {
                        if let (Some(inhibit), Some(seat), Some(surface)) = (
                            data.inhibit.as_ref(),
                            data.seat.as_ref(),
                            data.surfaces.last(),
                        ) {
                            inhibit.inhibit_shortcuts(surface, seat, &qh, ());
                        }
                    }
                    Command::ToplevelBuffered {
                        title,
                        app_id,
                        width,
                        height,
                    } => {
                        if let (Some(compositor), Some(wm_base), Some(shm)) = (
                            data.compositor.as_ref(),
                            data.wm_base.as_ref(),
                            data.shm.as_ref(),
                        ) {
                            let surface = compositor.create_surface(&qh, ());
                            let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
                            let toplevel = xdg_surface.get_toplevel(&qh, ());
                            toplevel.set_title(title);
                            toplevel.set_app_id(app_id);
                            let stride = width * 4;
                            let size = stride * height;
                            let seq = BUFFER_SEQ.fetch_add(1, Ordering::Relaxed);
                            let path = std::env::temp_dir()
                                .join(format!("sora-test-{}-{seq}.buf", std::process::id()));
                            let file = std::fs::OpenOptions::new()
                                .read(true)
                                .write(true)
                                .create_new(true)
                                .open(&path)
                                .unwrap();
                            file.set_len(size as u64).unwrap();
                            let _ = std::fs::remove_file(&path);
                            let pool = shm.create_pool(file.as_fd(), size, &qh, ());
                            let buffer = pool.create_buffer(
                                0,
                                width,
                                height,
                                stride,
                                wl_shm::Format::Argb8888,
                                &qh,
                                (),
                            );
                            surface.attach(Some(&buffer), 0, 0);
                            surface.damage(0, 0, width, height);
                            surface.commit();
                            data.surfaces.push(surface);
                            data.xdg_surfaces.push(xdg_surface);
                            data.toplevels.push(toplevel);
                            data.pools.push(pool);
                            data.buffers.push(buffer);
                        }
                    }
                    Command::WindowGeometry {
                        x,
                        y,
                        width,
                        height,
                    } => {
                        if let (Some(xdg_surface), Some(surface)) =
                            (data.xdg_surfaces.last(), data.surfaces.last())
                        {
                            xdg_surface.set_window_geometry(x, y, width, height);
                            surface.commit();
                        }
                    }
                    Command::Popup { grab } => {
                        if let (Some(compositor), Some(wm_base), Some(parent)) = (
                            data.compositor.as_ref(),
                            data.wm_base.as_ref(),
                            data.xdg_surfaces.last(),
                        ) {
                            let positioner = wm_base.create_positioner(&qh, ());
                            positioner.set_size(50, 50);
                            positioner.set_anchor_rect(0, 0, 10, 10);
                            let surface = compositor.create_surface(&qh, ());
                            let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
                            let popup = xdg_surface.get_popup(Some(parent), &positioner, &qh, ());
                            if let (true, Some(seat)) = (grab, &data.seat) {
                                popup.grab(seat, 0);
                            }
                            surface.frame(&qh, ());
                            surface.commit();
                            data.popups.push((popup, xdg_surface, surface));
                        }
                    }
                    Command::DestroyLastPopup => {
                        if let Some((popup, xdg_surface, surface)) = data.popups.pop() {
                            popup.destroy();
                            xdg_surface.destroy();
                            surface.destroy();
                        }
                    }
                    Command::DestroyLastToplevel => {
                        if let Some(toplevel) = data.toplevels.pop() {
                            toplevel.destroy();
                        }
                        if let Some(xdg_surface) = data.xdg_surfaces.pop() {
                            xdg_surface.destroy();
                        }
                        if let Some(surface) = data.surfaces.pop() {
                            surface.destroy();
                        }
                    }
                    Command::Layer {
                        height,
                        exclusive,
                        bottom,
                    } => {
                        if let Some(layer_shell) = data.layer_shell.as_ref() {
                            let surface = data.compositor.as_ref().unwrap().create_surface(&qh, ());
                            let layer_surface = layer_shell.get_layer_surface(
                                &surface,
                                None,
                                zwlr_layer_shell_v1::Layer::Top,
                                "test".to_string(),
                                &qh,
                                (),
                            );
                            let mut anchor = Anchor::Left | Anchor::Right;
                            anchor |= if bottom { Anchor::Bottom } else { Anchor::Top };
                            layer_surface.set_anchor(anchor);
                            layer_surface.set_size(0, height.max(0) as u32);
                            layer_surface.set_exclusive_zone(exclusive);
                            surface.commit();
                            data.layer_surfaces.push(surface);
                            data.layers.push(layer_surface);
                        }
                    }
                    Command::DrawLastLayer { width, height } => {
                        if let (Some(surface), Some(shm)) =
                            (data.layer_surfaces.last(), data.shm.as_ref())
                        {
                            let size = width * 4 * height;
                            let seq = BUFFER_SEQ.fetch_add(1, Ordering::Relaxed);
                            let path = std::env::temp_dir()
                                .join(format!("sora-test-{}-{seq}.buf", std::process::id()));
                            let file = std::fs::OpenOptions::new()
                                .read(true)
                                .write(true)
                                .create_new(true)
                                .open(&path)
                                .unwrap();
                            file.set_len(size as u64).unwrap();
                            let _ = std::fs::remove_file(&path);
                            let pool = shm.create_pool(file.as_fd(), size, &qh, ());
                            let format = wl_shm::Format::Argb8888;
                            let buffer =
                                pool.create_buffer(0, width, height, width * 4, format, &qh, ());
                            surface.attach(Some(&buffer), 0, 0);
                            surface.damage(0, 0, width, height);
                            surface.commit();
                            data.pools.push(pool);
                            data.buffers.push(buffer);
                        }
                    }
                    Command::UnmapLastLayer => {
                        if let Some(layer) = data.layers.pop() {
                            layer.destroy();
                        }
                        if let Some(surface) = data.layer_surfaces.pop() {
                            surface.attach(None, 0, 0);
                            surface.commit();
                        }
                    }
                    Command::DestroyLastLayer => {
                        if let Some(layer) = data.layers.pop() {
                            layer.destroy();
                        }
                        if let Some(surface) = data.layer_surfaces.pop() {
                            surface.destroy();
                        }
                    }
                    Command::Pump => {}
                    Command::Quit => break,
                }
                event_queue.roundtrip(&mut data).unwrap();
                let _ = reply_tx.send(());
            }
        });

        let mut server = Self {
            display,
            state,
            commands,
            replies,
            client: Some(client),
            pointer_events,
            touch_events,
            frames_done,
        };
        server.pump();
        server
    }

    pub(crate) fn pump(&mut self) {
        let _ = self.display.dispatch_clients(&mut self.state);
        let _ = self.display.flush_clients();
    }

    pub(crate) fn call(&mut self, command: Command) {
        self.commands.send(command).unwrap();
        for _ in 0..2000 {
            self.pump();
            match self.replies.try_recv() {
                Ok(()) => return,
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        panic!("test client command timed out");
    }

    /// Plugs in another screen, right of the ones there are.
    pub(crate) fn add_output(&mut self, name: &str, size: (i32, i32)) {
        let output = Output::new(
            name.to_string(),
            PhysicalProperties {
                size: (300, 200).into(),
                subpixel: Subpixel::Unknown,
                make: "test".to_string(),
                model: "test".to_string(),
            },
        );
        let mode = Mode {
            size: size.into(),
            refresh: 60_000,
        };
        output.change_current_state(Some(mode), None, Some(Scale::Integer(1)), None);
        assert!(self.state.add_screen(output, size.into()));
    }

    pub(crate) fn toplevel(&mut self, title: &str, app_id: &str) {
        self.call(Command::Toplevel {
            title: title.to_string(),
            app_id: app_id.to_string(),
        });
    }

    /// Creates a toplevel with a committed shm buffer so it has a real
    /// surface size/input region for pointer hit-testing.
    pub(crate) fn toplevel_buffered(&mut self, title: &str, app_id: &str, width: i32, height: i32) {
        self.call(Command::ToplevelBuffered {
            title: title.to_string(),
            app_id: app_id.to_string(),
            width,
            height,
        });
        // This client never answers a configure; do not wait for it.
        if let Some(entry) = self.state.windows.last_mut() {
            entry.born -= Duration::from_secs(1);
        }
    }

    pub(crate) fn pump_events(&mut self) {
        self.call(Command::Pump);
    }

    pub(crate) fn take_pointer_events(&self) -> Vec<PointerEvent> {
        std::mem::take(&mut *self.pointer_events.lock().unwrap())
    }

    pub(crate) fn take_touch_events(&self) -> Vec<TouchEvent> {
        std::mem::take(&mut *self.touch_events.lock().unwrap())
    }

    pub(crate) fn layer(&mut self, height: i32, exclusive: i32, bottom: bool) {
        self.call(Command::Layer {
            height,
            exclusive,
            bottom,
        });
    }

    /// Maps a layer surface like `layer` and draws it, so it is visible.
    pub(crate) fn layer_buffered(&mut self, height: i32, bottom: bool) {
        self.layer(height, height, bottom);
        self.call(Command::DrawLastLayer {
            width: 1000,
            height,
        });
    }

    pub(crate) fn destroy_last_toplevel(&mut self) {
        self.call(Command::DestroyLastToplevel);
    }

    pub(crate) fn destroy_last_layer(&mut self) {
        self.call(Command::DestroyLastLayer);
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Quit);
        if let Some(client) = self.client.take() {
            // The client may still be inside its initial roundtrip; keep
            // answering or the join never returns.
            while !client.is_finished() {
                self.pump();
                thread::sleep(Duration::from_millis(1));
            }
            let _ = client.join();
        }
    }
}
