//! sora — a tiling Wayland compositor.
//!
//! M1: nested (winit) backend with xdg-toplevel rendering, damage tracking,
//! pointer/keyboard input routing and click-to-focus. Tiling arrives in M2.

mod layout;
mod state;

use std::{sync::Arc, time::Instant};

use crate::layout::Layout;
use smithay::reexports::wayland_server::Resource as _;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, ButtonState, Event as _, InputEvent, KeyState, KeyboardKeyEvent,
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
    utils::{Logical, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{
        compositor::CompositorState, output::OutputManagerState, seat::WaylandFocus,
        selection::data_device::DataDeviceState, shell::xdg::XdgShellState, shm::ShmState,
    },
};
use state::{ClientState, Sora};

const CLEAR_COLOR: Color32F = Color32F::new(0.1, 0.1, 0.12, 1.0);

/// Number of workspaces created at startup.
const NUM_WORKSPACES: usize = 4;

// Linux input keycodes (input-event-codes.h). Compositor-internal binds only;
// a config-driven keymap arrives in M3.
const KEY_SUPER_L: u32 = 125;
const KEY_SUPER_R: u32 = 126;
const KEY_SHIFT_L: u32 = 42;
const KEY_SHIFT_R: u32 = 54;
const KEY_Q: u32 = 16;
const KEY_V: u32 = 25;
const KEY_1: u32 = 2;
const KEY_9: u32 = 10;
const KEY_H: u32 = 35;
const KEY_J: u32 = 36;
const KEY_K: u32 = 37;
const KEY_L: u32 = 38;

/// Handles a key pressed while Super is held. Returns true if consumed.
fn handle_keybind(state: &mut Sora, code: u32, area: Rectangle<i32, Logical>) -> bool {
    match code {
        KEY_Q => {
            state.close_focused();
            true
        }
        KEY_V => {
            state.toggle_floating(area);
            true
        }
        KEY_1..=KEY_9 => {
            let index = (code - KEY_1) as usize;
            if state.shift_held {
                state.move_focused_to_workspace(index);
            } else {
                let serial = state.next_serial();
                state.switch_workspace(index, serial);
            }
            true
        }
        KEY_H | KEY_J => {
            let serial = state.next_serial();
            state.cycle_focus(-1, serial);
            true
        }
        KEY_K | KEY_L => {
            let serial = state.next_serial();
            state.cycle_focus(1, serial);
            true
        }
        _ => false,
    }
}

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
        layouts: (0..NUM_WORKSPACES).map(|_| Layout::new()).collect(),
        active_workspace: 0,
        focused: None,
        workspace_focus: vec![None; NUM_WORKSPACES],
        next_window_id: 0,
        layout_dirty: true,
        super_held: false,
        shift_held: false,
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
                let keycode = event.key_code();
                let code: u32 = keycode.raw();
                let pressed = event.state() == KeyState::Pressed;
                match code {
                    KEY_SUPER_L | KEY_SUPER_R => state.super_held = pressed,
                    KEY_SHIFT_L | KEY_SHIFT_R => state.shift_held = pressed,
                    _ => {}
                }
                let is_super = code == KEY_SUPER_L || code == KEY_SUPER_R;
                if pressed && state.super_held && !is_super {
                    let factor = backend.scale_factor();
                    let size = backend.window_size();
                    let area = Rectangle::from_size(Size::from((
                        (size.w as f64 / factor).round() as i32,
                        (size.h as f64 / factor).round() as i32,
                    )));
                    if handle_keybind(&mut state, code, area) {
                        // Consumed by the compositor: never reaches clients.
                        return;
                    }
                }
                let serial = state.next_serial();
                let time = event.time() as u32;
                keyboard.input::<(), _>(
                    &mut state,
                    keycode,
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
        // changes repaint the whole frame. Only the active workspace renders.
        let active = state.active_workspace;
        let mut damage: Option<Rectangle<i32, Physical>> =
            state.full_damage.then(|| Rectangle::from_size(size));
        for entry in state.windows.iter().filter(|e| e.workspace == active) {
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
                for entry in state.windows.iter().filter(|e| e.workspace == active) {
                    entry.window.with_surfaces(|surface, _| {
                        use smithay::wayland::compositor::SurfaceAttributes;
                        use smithay::wayland::compositor::with_states;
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
            for entry in state.windows.iter().filter(|e| e.workspace == active) {
                if std::env::var_os("SORA_RENDER_DEBUG").is_some()
                    && let Some(surface) = entry.window.wl_surface()
                {
                    use smithay::backend::renderer::utils::with_renderer_surface_state;
                    use smithay::reexports::wayland_server::Resource as _;
                    let info = with_renderer_surface_state(surface.as_ref(), |state| {
                        (
                            state.buffer().map(|buffer| format!("{:?}", buffer.id())),
                            state.buffer_size(),
                            state.view().map(|view| format!("{:?}", view)),
                        )
                    });
                    tracing::debug!(
                        geometry = ?entry.window.geometry(),
                        ?info,
                        "render window state"
                    );
                }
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
            // Draw ALL elements over the full frame. The clear above wipes
            // everything, so clipping element drawing to the (partial) frame
            // damage would erase windows that are not dirty in this frame.
            draw_render_elements(
                &mut frame,
                scale.to_f64(),
                &elements,
                &[Rectangle::from_size(size)],
            )?;
            // The nested compositor handles presentation sync for us, so the
            // fence is intentionally ignored here (M1+ will await it on DRM).
            let _ = frame.finish()?;

            let time = start.elapsed().as_millis() as u32;
            for entry in state.windows.iter_mut().filter(|e| e.workspace == active) {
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
