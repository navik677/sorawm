//! sora — a tiling Wayland compositor.
//!
//! M1: nested (winit) backend with xdg-toplevel rendering, damage tracking,
//! pointer/keyboard input routing and click-to-focus. Tiling arrives in M2.

mod layout;
mod state;

use std::{sync::Arc, time::Instant};

use crate::layout::Layout;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, ButtonState, Event as _, InputEvent, KeyboardKeyEvent,
            MouseButton, PointerButtonEvent,
        },
        renderer::{
            Color32F, Frame, Renderer,
            element::{AsRenderElements, surface::WaylandSurfaceRenderElement},
            gles::GlesRenderer,
            utils::draw_render_elements,
        },
        winit::{self, WinitEvent},
    },
    desktop::PopupManager,
    input::{
        SeatState,
        keyboard::FilterResult,
        pointer::{ButtonEvent, MotionEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        wayland_server::{Client, Display, ListeningSocket},
        winit::platform::pump_events::PumpStatus,
    },
    utils::{Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{
        compositor::CompositorState, output::OutputManagerState, seat::WaylandFocus,
        selection::data_device::DataDeviceState, shell::xdg::XdgShellState, shm::ShmState,
    },
};
use smithay::reexports::wayland_server::Resource as _;
use state::{ClientState, Sora};

const CLEAR_COLOR: Color32F = Color32F::new(0.1, 0.1, 0.12, 1.0);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    run()
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut display: Display<Sora> = Display::new()?;
    let dh = display.handle();

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "sora");
    let keyboard = seat.add_keyboard(Default::default(), 200, 200)?;
    let pointer = seat.add_pointer();

    let mut state = Sora {
        compositor_state: CompositorState::new::<Sora>(&dh),
        xdg_shell_state: XdgShellState::new::<Sora>(&dh),
        shm_state: ShmState::new::<Sora>(&dh, vec![]),
        seat_state,
        data_device_state: DataDeviceState::new::<Sora>(&dh),
        seat,
        keyboard,
        windows: Vec::new(),
        layout: Layout::new(),
        next_window_id: 0,
        layout_dirty: true,
        popup_manager: PopupManager::default(),
        pointer_pos: Point::from((0.0, 0.0)),
        full_damage: true,
        serial: 0,
    };

    let listener = ListeningSocket::bind_auto("sora", 0..10)?;
    tracing::info!(
        socket = ?listener.socket_name(),
        "sora listening for Wayland clients"
    );

    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;
    let mut clients: Vec<Client> = Vec::new();
    let start = Instant::now();

    // Advertise a single nested output so clients can see a screen.
    let output = Output::new(
        "NESTED-0".to_string(),
        PhysicalProperties {
            size: (508, 305).into(),
            subpixel: Subpixel::Unknown,
            make: "sora".to_string(),
            model: "nested".to_string(),
        },
    );
    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };
    output.change_current_state(
        Some(mode),
        None,
        Some(smithay::output::Scale::Fractional(backend.scale_factor())),
        None,
    );
    output.set_preferred(mode);
    let _wl_output_global = output.create_global::<Sora>(&dh);
    let _output_manager = OutputManagerState::new_with_xdg_output::<Sora>(&dh);

    loop {
        state.prune_dead();

        let keyboard = state.keyboard.clone();
        let status = winit.dispatch_new_events(|event| match event {
            WinitEvent::Resized { .. } => {
                state.full_damage = true;
                state.layout_dirty = true;
                output.change_current_state(
                    Some(Mode {
                        size: backend.window_size(),
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
            }
            WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
                let scale = Scale::from(backend.scale_factor());
                let pos = Point::<f64, Physical>::from((event.x(), event.y()));
                let logical = pos.to_logical(scale);
                state.pointer_pos = logical;
                let focus = state.pointer_focus(logical);
                let location = focus.as_ref().map(|(_, local)| *local).unwrap_or(logical);
                let serial = state.next_serial();
                let time = event.time() as u32;
                pointer.motion(
                    &mut state,
                    focus,
                    &MotionEvent {
                        location,
                        serial,
                        time,
                    },
                );
            }
            WinitEvent::Input(InputEvent::PointerButton { event }) => {
                let serial = state.next_serial();
                let time = event.time() as u32;
                if event.state() == ButtonState::Pressed
                    && event.button() == Some(MouseButton::Left)
                    && let Some(index) = state.window_at(state.pointer_pos)
                {
                    state.focus_window(index, serial);
                }
                let button_event = ButtonEvent {
                    serial,
                    time,
                    button: event.button_code(),
                    state: event.state(),
                };
                pointer.button(&mut state, &button_event);
            }
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                let serial = state.next_serial();
                let time = event.time() as u32;
                keyboard.input::<(), _>(
                    &mut state,
                    event.key_code(),
                    event.state(),
                    serial,
                    time,
                    |_, _, _| FilterResult::Forward,
                );
            }
            _ => {}
        });

        match status {
            PumpStatus::Continue => {}
            PumpStatus::Exit(_) => {
                tracing::info!("window closed, shutting down");
                return Ok(());
            }
        }

        let scale = Scale::from(backend.scale_factor());
        let size = backend.window_size();

        if state.layout_dirty {
            state.layout_dirty = false;
            let factor = backend.scale_factor();
            let logical = Size::from((
                (size.w as f64 / factor).round() as i32,
                (size.h as f64 / factor).round() as i32,
            ));
            state.apply_layout(Rectangle::from_size(logical));
        }

        // Union of the damaged regions of all dirty windows; structural
        // changes repaint the whole frame.
        let mut damage: Option<Rectangle<i32, Physical>> =
            state.full_damage.then(|| Rectangle::from_size(size));
        for entry in &state.windows {
            if !entry.dirty {
                continue;
            }
            let loc = entry.loc.to_physical_precise_round(scale);
            let size = entry
                .window
                .geometry()
                .size
                .to_physical_precise_round(scale);
            let rect = Rectangle::new(loc, size);
            damage = Some(match damage {
                Some(acc) => acc.merge(rect),
                None => rect,
            });
        }

        let Some(damage) = damage else {
            // Idle: nothing changed, skip rendering and submission.
            accept_and_dispatch(&mut display, &mut state, &listener, &mut clients)?;
            continue;
        };

        {
            let (renderer, mut framebuffer) = backend.bind()?;

            if std::env::var_os("SORA_TREE_DEBUG").is_some() {
                for entry in &state.windows {
                    entry.window.with_surfaces(|surface, _| {
                        use smithay::wayland::compositor::with_states;
                        use smithay::wayland::compositor::SurfaceAttributes;
                        let has_buffer = with_states(surface, |states| {
                            states
                                .cached_state
                                .get::<SurfaceAttributes>()
                                .current()
                                .buffer
                                .is_some()
                        });
                        tracing::debug!(surface = ?surface.id(), has_buffer, "tree surface");
                    });
                }
            }
            let mut elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = Vec::new();
            for entry in &state.windows {
                let loc = entry.loc.to_physical_precise_round(scale);
                elements.extend(AsRenderElements::render_elements(
                    &entry.window,
                    renderer,
                    loc,
                    scale,
                    1.0,
                ));
                tracing::debug!(
                    geometry = ?entry.window.geometry(),
                    loc = ?loc,
                    "rendering window"
                );
            }
            tracing::debug!(?damage, elements = elements.len(), "rendering frame");

            let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
            // Clear the full frame: regions outside the damage rectangle may
            // hold stale or uninitialized framebuffer contents.
            frame.clear(CLEAR_COLOR, &[Rectangle::from_size(size)])?;
            draw_render_elements(&mut frame, scale.to_f64(), &elements, &[damage])?;
            // The nested compositor handles presentation sync for us, so the
            // fence is intentionally ignored here (M1+ will await it on DRM).
            let _ = frame.finish()?;

            let time = start.elapsed().as_millis() as u32;
            for entry in &mut state.windows {
                if let Some(surface) = entry.window.wl_surface() {
                    state::send_frames(&surface, time);
                }
                entry.dirty = false;
            }
            state.full_damage = false;
        }

        accept_and_dispatch(&mut display, &mut state, &listener, &mut clients)?;
        backend.submit(Some(&[damage]))?;
    }
}

/// Accepts pending clients and dispatches + flushes Wayland events.
fn accept_and_dispatch(
    display: &mut Display<Sora>,
    state: &mut Sora,
    listener: &ListeningSocket,
    clients: &mut Vec<Client>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(stream) = listener.accept()? {
        let client = display
            .handle()
            .insert_client(stream, Arc::new(ClientState::default()))?;
        clients.push(client);
    }
    display.dispatch_clients(state)?;
    display.flush_clients()?;
    Ok(())
}
