//! sora — a tiling Wayland compositor.
//!
//! Nested (winit) backend with xdg-toplevel rendering, dwindle tiling,
//! animations, layer-shell, session lock, IPC and pointer/keyboard input.

mod anim;
mod config;
mod ipc;
mod layout;
mod state;
mod zwlr_toplevel;

use std::{collections::HashSet, sync::Arc, time::Instant};

use crate::layout::Layout;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, ButtonState, Event as _, InputEvent, KeyState, KeyboardKeyEvent,
            MouseButton, PointerButtonEvent,
        },
        renderer::{
            Color32F, Frame, Renderer,
            element::{AsRenderElements, Kind, surface::WaylandSurfaceRenderElement},
            gles::GlesRenderer,
            utils::draw_render_elements,
        },
        winit::{self, WinitEvent},
    },
    desktop::{PopupManager, layer_map_for_output},
    input::{
        SeatState,
        keyboard::ModifiersState,
        pointer::{ButtonEvent, MotionEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        wayland_server::{Client, Display, ListeningSocket},
        winit::platform::pump_events::PumpStatus,
    },
    utils::{Logical, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{
        compositor::{CompositorState, with_states},
        foreign_toplevel_list::ForeignToplevelListState,
        idle_inhibit::IdleInhibitManagerState,
        output::OutputManagerState,
        seat::WaylandFocus,
        selection::data_device::DataDeviceState,
        session_lock::{SessionLockHandler, SessionLockManagerState},
        shell::{
            wlr_layer::{Layer as WlrLayer, WlrLayerShellState},
            xdg::XdgShellState,
        },
        shm::ShmState,
    },
};
use state::{ClientState, Sora};

const CLEAR_COLOR: Color32F = Color32F::new(0.1, 0.1, 0.12, 1.0);
const BORDER_ACTIVE: Color32F = Color32F::new(0.3, 0.55, 1.0, 1.0);
const BORDER_INACTIVE: Color32F = Color32F::new(0.25, 0.25, 0.3, 1.0);
/// Offset of the floating-window drop shadow, in physical pixels.
const SHADOW_OFFSET: i32 = 6;
/// Linux evdev keycode for Escape (dismisses popup grabs).
const KEY_ESC: u32 = 1;

/// Maps xkb's modifier state to the compositor's `config::MOD_*` bitmask.
fn mods_mask(mods: &ModifiersState) -> u8 {
    let mut mask = 0;
    if mods.logo {
        mask |= config::MOD_SUPER;
    }
    if mods.shift {
        mask |= config::MOD_SHIFT;
    }
    if mods.ctrl {
        mask |= config::MOD_CTRL;
    }
    if mods.alt {
        mask |= config::MOD_ALT;
    }
    mask
}

/// Default config path (`$XDG_CONFIG_HOME/sora/config.toml`).
fn config_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
                .join(".config")
        });
    base.join("sora").join("config.toml")
}

/// Last-modified time of a file, for config hot-reload polling.
fn mtime_of(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// Handles a key press against the config keymap. Returns true if consumed.
fn handle_keybind(state: &mut Sora, code: u32, area: Rectangle<i32, Logical>) -> bool {
    // Keybinds are inert while a session lock is up.
    if state.locked {
        return false;
    }
    let Some(bind) = state
        .config
        .binds
        .iter()
        .find(|bind| bind.key == code && config::mods_mask(&bind.mods) == state.held_mods)
    else {
        return false;
    };
    tracing::debug!(action = ?bind.action, "keybind matched");
    match bind.action.clone() {
        config::Action::Close => state.close_focused(),
        config::Action::ToggleFloating => state.toggle_floating(area),
        config::Action::ToggleMaximized => state.toggle_maximized(),
        config::Action::ToggleFullscreen => state.toggle_fullscreen(),
        config::Action::ToggleMinimized => state.toggle_minimized(),
        config::Action::Exit => state.should_exit = true,
        config::Action::Workspace(index) => {
            let serial = state.next_serial();
            state.switch_workspace(index, serial);
        }
        config::Action::MoveToWorkspace(index) => state.move_focused_to_workspace(index),
        config::Action::FocusNext | config::Action::FocusPrev => {
            let delta = if bind.action == config::Action::FocusNext {
                1
            } else {
                -1
            };
            let serial = state.next_serial();
            state.cycle_focus(delta, serial);
        }
        config::Action::SwapNext | config::Action::SwapPrev => {
            let delta = if bind.action == config::Action::SwapNext {
                1
            } else {
                -1
            };
            state.swap_focused(delta);
        }
        config::Action::Spawn(cmd) => spawn_command(&cmd, &state.wayland_display),
    }
    true
}

/// Spawns `cmd` through `sh -c`, pointed at sora's Wayland socket so the
/// child joins this compositor instead of the parent session's.
fn spawn_command(cmd: &str, wayland_display: &str) {
    use std::process::{Command, Stdio};
    match Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .env("WAYLAND_DISPLAY", wayland_display)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => tracing::info!(cmd, "spawned"),
        Err(err) => tracing::warn!(error = %err, cmd, "spawn failed"),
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

    let config_path = config_path();
    let config = config::load_or_default(&config_path);
    let workspaces = config.workspaces;
    let mut config_mtime = mtime_of(&config_path);
    tracing::info!(
        path = %config_path.display(),
        workspaces,
        binds = config.binds.len(),
        "config loaded"
    );

    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;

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
    // Idle-inhibit global: dispatch delegates to the stateless manager type,
    // so only the global registration matters here.
    let _idle_inhibit = IdleInhibitManagerState::new::<Sora>(&dh);

    let mut state = Sora {
        compositor_state: CompositorState::new::<Sora>(&dh),
        xdg_shell_state: XdgShellState::new::<Sora>(&dh),
        layer_shell: WlrLayerShellState::new::<Sora>(&dh),
        foreign_toplevel: ForeignToplevelListState::new::<Sora>(&dh),
        zwlr_toplevel: crate::zwlr_toplevel::ZwlrToplevelState::new::<Sora>(&dh),
        idle_inhibitors: Vec::new(),
        session_lock: SessionLockManagerState::new::<Sora, _>(&dh, |_client: &Client| true),
        lock_surfaces: Vec::new(),
        locked: false,
        lock_surfaces_seen: false,
        output: output.clone(),
        shm_state: ShmState::new::<Sora>(&dh, vec![]),
        seat_state,
        data_device_state: DataDeviceState::new::<Sora>(&dh),
        seat,
        keyboard,
        windows: Vec::new(),
        layouts: (0..workspaces)
            .map(|_| {
                let mut layout = Layout::new();
                layout.set_gap(config.gap);
                layout
            })
            .collect(),
        active_workspace: 0,
        focused: None,
        workspace_focus: vec![None; workspaces],
        next_window_id: 0,
        layout_dirty: true,
        held_mods: 0,
        config,
        wayland_display: String::new(),
        should_exit: false,
        output_size: Size::from((0, 0)),
        popup_manager: PopupManager::default(),
        pointer_pos: Point::from((0.0, 0.0)),
        last_tiling_zone: None,
        drag: None,
        popup_grab: None,
        ws_anim: None,
        full_damage: true,
        serial: 0,
    };

    let listener = ListeningSocket::bind_auto("sora", 0..10)?;
    state.wayland_display = listener
        .socket_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    tracing::info!(
        socket = ?listener.socket_name(),
        "sora listening for Wayland clients"
    );

    state.output_size = Size::from((
        (backend.window_size().w as f64 / backend.scale_factor()).round() as i32,
        (backend.window_size().h as f64 / backend.scale_factor()).round() as i32,
    ));
    let mut ipc = ipc::IpcServer::bind();
    let mut clients: Vec<Client> = Vec::new();
    let start = Instant::now();
    let mut prev = start;
    let render_debug = std::env::var_os("SORA_RENDER_DEBUG").is_some();
    // Key codes (evdev) whose press was consumed by a keybind: the matching
    // release must not leak to the focused client either.
    let mut consumed_keys: HashSet<u32> = HashSet::new();

    loop {
        state.prune_dead();
        state.popup_manager.cleanup();

        let keyboard = state.keyboard.clone();
        let status = winit.dispatch_new_events(|event| match event {
            WinitEvent::Resized { .. } => {
                state.full_damage = true;
                state.layout_dirty = true;
                state.output_size = Size::from((
                    (backend.window_size().w as f64 / backend.scale_factor()).round() as i32,
                    (backend.window_size().h as f64 / backend.scale_factor()).round() as i32,
                ));
                output.change_current_state(
                    Some(Mode {
                        size: backend.window_size(),
                        refresh: 60_000,
                    }),
                    None,
                    // Keep the fractional scale: layer-shell geometry and
                    // the tiling zone derive logical sizes from it.
                    Some(smithay::output::Scale::Fractional(backend.scale_factor())),
                    None,
                );
                if state.locked {
                    state.resize_lock_surfaces();
                }
            }
            WinitEvent::Focus(false) => {
                // Key releases may be lost while the parent window is
                // unfocused; reset modifier state so binds cannot stick.
                state.held_mods = 0;
                keyboard.set_modifier_state(ModifiersState::default());
                consumed_keys.clear();
            }
            WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
                let scale = Scale::from(backend.scale_factor());
                let pos = Point::<f64, Physical>::from((event.x(), event.y()));
                let logical = pos.to_logical(scale);
                tracing::debug!(?logical, "pointer motion");
                state.pointer_pos = logical;
                // While a floating-window grab is active the pointer is
                // compositor-only: drive the grab, never the client.
                if let Some(grab) = state.drag.clone() {
                    state.apply_drag(&grab, logical);
                } else {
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
            }
            WinitEvent::Input(InputEvent::PointerButton { event }) => {
                let serial = state.next_serial();
                let time = event.time() as u32;
                let mut swallow = false;
                // Layer surfaces sit above windows: a press there must not
                // focus or drag a window underneath.
                let on_layer = if event.state() == ButtonState::Pressed {
                    state.layer_surface_at(state.pointer_pos).is_some()
                } else {
                    false
                };
                if event.state() == ButtonState::Pressed {
                    // An open grab popup consumes clicks outside its area:
                    // dismiss the popup chain instead of delivering the press.
                    if !state.locked && state.popup_grab.is_some() {
                        let hit = state.pointer_focus(state.pointer_pos).map(|(s, _)| s);
                        if state.dismiss_popup_grab_at(hit.as_ref()) {
                            swallow = true;
                        }
                    }
                    // alt + press on a floating window: move (left) or
                    // resize (right) grab instead of a plain click.
                    if !swallow
                        && !state.locked
                        && state.held_mods & config::MOD_ALT != 0
                        && !on_layer
                        && let Some(index) = state.window_at(state.pointer_pos)
                    {
                        let id = state.windows[index].id;
                        state.focus_window(index, serial);
                        state.start_drag(
                            id,
                            event.button() == Some(MouseButton::Right),
                            state.pointer_pos,
                        );
                        swallow = state.drag.is_some();
                    }
                } else if state.drag.is_some() {
                    // Grab release: the client never saw the press.
                    state.drag = None;
                    swallow = true;
                }
                if !swallow {
                    if !state.locked
                        && event.state() == ButtonState::Pressed
                        && event.button() == Some(MouseButton::Left)
                    {
                        if on_layer {
                            // Give keyboard focus to interactive layer
                            // surfaces (Exclusive/OnDemand); never focus the
                            // window underneath.
                            state.focus_layer_at(state.pointer_pos, serial);
                        } else if let Some(index) = state.window_at(state.pointer_pos) {
                            state.focus_window(index, serial);
                        }
                    }
                    let button_event = ButtonEvent {
                        serial,
                        time,
                        button: event.button_code(),
                        state: event.state(),
                    };
                    pointer.button(&mut state, &button_event);
                }
            }
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                let keycode = event.key_code();
                // smithay delivers xkb keycodes (evdev + 8); the config
                // keymap is evdev-based.
                let code: u32 = keycode.raw().saturating_sub(8);
                let pressed = event.state() == KeyState::Pressed;
                // Let smithay/xkb update its keyboard state first, then decide
                // synchronously whether the compositor consumes the event.
                let (consumed, mods_changed) = keyboard.input_intercept::<bool, _>(
                    &mut state,
                    keycode,
                    event.state(),
                    |state, mods, _| {
                        state.held_mods = mods_mask(mods);
                        if pressed {
                            // Escape dismisses an active popup grab chain.
                            if code == KEY_ESC && !state.locked && state.dismiss_popup_grab_at(None)
                            {
                                consumed_keys.insert(code);
                                return true;
                            }
                            let factor = backend.scale_factor();
                            let size = backend.window_size();
                            let area = Rectangle::from_size(Size::from((
                                (size.w as f64 / factor).round() as i32,
                                (size.h as f64 / factor).round() as i32,
                            )));
                            tracing::debug!(code, held_mods = state.held_mods, "key press");
                            if handle_keybind(state, code, area) {
                                consumed_keys.insert(code);
                                return true;
                            }
                            false
                        } else {
                            // Swallow the release of a consumed press.
                            consumed_keys.remove(&code)
                        }
                    },
                );
                if consumed {
                    // Consumed by the compositor: never reaches clients.
                    return;
                }
                let serial = state.next_serial();
                let time = event.time() as u32;
                keyboard.input_forward(
                    &mut state,
                    keycode,
                    event.state(),
                    serial,
                    time,
                    mods_changed,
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

        if state.should_exit {
            tracing::info!("exit requested via IPC or bind");
            return Ok(());
        }

        // Advance animations; keep repainting while any spring moves.
        let now = Instant::now();
        let dt = (now - prev).as_secs_f64().min(0.05);
        prev = now;
        for entry in state.windows.iter_mut() {
            if entry.alpha.step(dt) {
                entry.dirty = true;
                state.full_damage = true;
            }
        }
        // Workspace carousel keeps repainting until the spring settles.
        if let Some(anim) = &mut state.ws_anim
            && anim.spring.step(dt)
        {
            state.full_damage = true;
        } else if state.ws_anim.is_some() {
            state.ws_anim = None;
            state.full_damage = true;
        }

        if let Some(ipc) = &mut ipc {
            ipc.poll(&mut state);
        }

        // Auto-unlock if the lock client died: no lock surface left alive.
        if state.locked && state.lock_surfaces_seen {
            state.lock_surfaces.retain(|ls| ls.alive());
            if state.lock_surfaces.is_empty() {
                state.unlock();
            }
        }

        // Hot-reload: poll the config file for changes (cheap stat per frame).
        let mtime = mtime_of(&config_path);
        if mtime != config_mtime {
            config_mtime = mtime;
            state.config = config::load_or_default(&config_path);
            // Propagate the new gap to every workspace layout and re-tile;
            // also reconcile the workspace count (grow or shrink safely).
            let gap = state.config.gap;
            let workspaces = state.config.workspaces;
            state.set_workspace_count(workspaces);
            for layout in &mut state.layouts {
                layout.set_gap(gap);
            }
            state.layout_dirty = true;
            tracing::info!(gap, workspaces, "config reloaded");
        }

        let scale = Scale::from(backend.scale_factor());
        let size = backend.window_size();

        if state.evict_utility_windows() {
            state.layout_dirty = true;
        }

        if state.layout_dirty {
            state.layout_dirty = false;
            // Re-arrange layer surfaces first: their exclusive zones shrink
            // the area available to tiles.
            let mut map = layer_map_for_output(&output);
            map.arrange();
            let zone = map.non_exclusive_zone();
            tracing::debug!(?zone, "tiling zone");
            state.last_tiling_zone = Some(zone);
            state.apply_layout(Rectangle::new(zone.loc, zone.size));
        }

        // Union of the damaged regions of all dirty windows; structural
        // changes repaint the whole frame. Only the active workspace renders.
        let active = state.active_workspace;
        // Hyprland-style carousel: while the transition spring runs, the
        // outgoing workspace slides out and the incoming one slides in;
        // both render as one moving picture. Offsets in physical px.
        let (anim_prev, anim_dir, anim_p) = match &state.ws_anim {
            Some(a) => (Some(a.prev), a.dir, a.spring.value),
            None => (None, 0.0, 1.0),
        };
        let in_scene = |ws: usize| ws == active || anim_prev == Some(ws);
        let slide_x = |ws: usize| -> i32 {
            if anim_prev.is_none() {
                return 0;
            }
            let w = size.w as f64;
            if ws == active {
                ((1.0 - anim_p) * anim_dir * w).round() as i32
            } else {
                (-anim_p * anim_dir * w).round() as i32
            }
        };
        let mut damage: Option<Rectangle<i32, Physical>> =
            state.full_damage.then(|| Rectangle::from_size(size));
        for entry in state
            .windows
            .iter()
            .filter(|e| in_scene(e.workspace) && !e.minimized && !e.utility)
        {
            if !entry.dirty {
                continue;
            }
            let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
                .to_physical_precise_round(scale);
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
            // Idle: nothing changed, skip rendering and submission. winit's
            // pump is non-blocking by design (zero-timeout pump_app_events),
            // so sleep briefly to keep the loop from spinning at 100% CPU.
            std::thread::sleep(std::time::Duration::from_millis(2));
            accept_and_dispatch(&mut display, &mut state, &listener, &mut clients)?;
            continue;
        };

        {
            let (renderer, mut framebuffer) = backend.bind()?;

            // Build render elements up-front (the renderer is borrowed
            // mutably by `render` below), keeping them per window in z-order.
            let mut prepared: Vec<(
                crate::layout::WindowId,
                Vec<WaylandSurfaceRenderElement<GlesRenderer>>,
            )> = Vec::new();
            for entry in state
                .windows
                .iter()
                .filter(|e| in_scene(e.workspace) && !e.minimized && !e.utility)
            {
                if render_debug && let Some(surface) = entry.window.wl_surface() {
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
                let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
                    .to_physical_precise_round(scale);
                let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                    AsRenderElements::render_elements(
                        &entry.window,
                        renderer,
                        loc,
                        scale,
                        entry.alpha.value as f32,
                    );
                prepared.push((entry.id, elements));
            }

            // Layer surfaces: Background/Bottom render below normal windows,
            // Top/Overlay above. Collected up-front for the same borrow reason.
            let mut layer_below: Vec<(u8, Vec<WaylandSurfaceRenderElement<GlesRenderer>>)> =
                Vec::new();
            let mut layer_above: Vec<(u8, Vec<WaylandSurfaceRenderElement<GlesRenderer>>)> =
                Vec::new();
            {
                let map = layer_map_for_output(&output);
                for layer in map.layers() {
                    let Some(geom) = map.layer_geometry(layer) else {
                        continue;
                    };
                    if geom.size.w <= 0 || geom.size.h <= 0 {
                        continue;
                    }
                    let loc = geom.loc.to_physical_precise_round(scale);
                    let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                        AsRenderElements::render_elements(layer, renderer, loc, scale, 1.0);
                    let order = match layer.layer() {
                        WlrLayer::Background => 0,
                        WlrLayer::Bottom => 1,
                        WlrLayer::Top => 2,
                        WlrLayer::Overlay => 3,
                    };
                    let bucket = if order <= 1 {
                        &mut layer_below
                    } else {
                        &mut layer_above
                    };
                    bucket.push((order, elements));
                }
            }

            // Session lock surfaces: built here because the renderer is
            // borrowed mutably by `render` below.
            let mut lock_elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = Vec::new();
            if state.locked {
                for lock_surface in state.lock_surfaces.iter() {
                    let surface = lock_surface.wl_surface().clone();
                    let element = with_states(&surface, |states| {
                        WaylandSurfaceRenderElement::from_surface(
                            renderer,
                            &surface,
                            states,
                            Point::<f64, Physical>::from((0.0, 0.0)),
                            1.0,
                            Kind::Unspecified,
                        )
                    });
                    match element {
                        Ok(Some(el)) => lock_elements.push(el),
                        Ok(None) => {}
                        Err(err) => tracing::warn!(error = ?err, "lock surface render failed"),
                    }
                }
                tracing::debug!(count = lock_elements.len(), "lock elements prepared");
            }

            let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
            // Clear the full frame: regions outside the damage rectangle may
            // hold stale or uninitialized framebuffer contents.
            frame.clear(CLEAR_COLOR, &[Rectangle::from_size(size)])?;
            // Draw ALL elements over the full frame. The clear above wipes
            // everything, so clipping element drawing to the (partial) frame
            // damage would erase windows that are not dirty in this frame.
            let full = Rectangle::from_size(size);
            let bw = (scale.x * 2.0).round().max(1.0) as i32;

            // Background/Bottom layer surfaces below the windows.
            layer_below.sort_by_key(|(order, _)| *order);
            for (_, elements) in layer_below {
                draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;
            }

            // Per window in z-order: shadow -> content -> border, so floating
            // shadows sit under their window and upper borders sit above
            // lower content.
            for (id, elements) in prepared {
                let Some(entry) = state.windows.iter().find(|entry| entry.id == id) else {
                    continue;
                };
                tracing::debug!(
                    title = %entry.title,
                    app_id = %entry.app_id,
                    geometry = ?entry.window.geometry(),
                    elements = elements.len(),
                    alpha = entry.alpha.value,
                    loc = ?entry.loc,
                    floating = entry.floating,
                    minimized = entry.minimized,
                    maximized = entry.maximized,
                    fullscreen = entry.fullscreen,
                    in_tree = state.layouts[entry.workspace].contains(entry.id),
                    "rendering window"
                );
                let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
                    .to_physical_precise_round(scale);
                let win_size = entry
                    .window
                    .geometry()
                    .size
                    .to_physical_precise_round(scale);
                let outer = Rectangle::new(loc, win_size);
                let visible = outer.size.w > 0 && outer.size.h > 0;

                if visible && entry.floating {
                    // Simple drop shadow: two offset dark layers.
                    for (off, alpha) in [(SHADOW_OFFSET * 2, 0.15), (SHADOW_OFFSET, 0.3)] {
                        let rect = Rectangle::new(
                            Point::<i32, Physical>::from((loc.x + off, loc.y + off)),
                            win_size,
                        );
                        frame.draw_solid(rect, &[full], Color32F::new(0.0, 0.0, 0.0, alpha))?;
                    }
                }

                draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;

                if !visible {
                    continue;
                }
                // Border bars: accent for the focused window, neutral rest.
                let color = if state.focused_window() == Some(id) {
                    BORDER_ACTIVE
                } else {
                    BORDER_INACTIVE
                };
                let bars = [
                    Rectangle::new(outer.loc, Size::from((outer.size.w, bw))),
                    Rectangle::new(
                        Point::<i32, Physical>::from((
                            outer.loc.x,
                            outer.loc.y + outer.size.h - bw,
                        )),
                        Size::from((outer.size.w, bw)),
                    ),
                    Rectangle::new(outer.loc, Size::from((bw, outer.size.h))),
                    Rectangle::new(
                        Point::<i32, Physical>::from((
                            outer.loc.x + outer.size.w - bw,
                            outer.loc.y,
                        )),
                        Size::from((bw, outer.size.h)),
                    ),
                ];
                for bar in bars {
                    frame.draw_solid(bar, &[full], color)?;
                }
            }

            // Top/Overlay layer surfaces (bars, launchers) above everything.
            layer_above.sort_by_key(|(order, _)| *order);
            for (_, elements) in layer_above {
                draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;
            }

            // Lock screens cover everything, including overlay layers.
            if state.locked && !lock_elements.is_empty() {
                draw_render_elements(&mut frame, scale.to_f64(), &lock_elements, &[full])?;
            }
            tracing::debug!(?damage, "rendering frame");

            // The nested compositor handles presentation sync for us, so the
            // fence is intentionally ignored here (M1+ will await it on DRM).
            let _ = frame.finish()?;

            let time = start.elapsed().as_millis() as u32;
            for entry in state
                .windows
                .iter_mut()
                .filter(|e| in_scene(e.workspace) && !e.minimized && !e.utility)
            {
                if let Some(surface) = entry.window.wl_surface() {
                    state::send_frames(&surface, time);
                }
                entry.dirty = false;
            }
            // Layer and lock surfaces need frame callbacks too: Qt-style
            // clients pace their rendering with wl_surface.frame and stall
            // after the first buffer without them.
            for layer in layer_map_for_output(&output).layers() {
                state::send_frames(layer.layer_surface().wl_surface(), time);
            }
            for lock in &state.lock_surfaces {
                state::send_frames(lock.wl_surface(), time);
            }
            state.full_damage = false;
        }

        accept_and_dispatch(&mut display, &mut state, &listener, &mut clients)?;
        // The frame is cleared and redrawn in full above, so the submitted
        // damage must cover the whole frame too (partial damage would leave
        // stale pixels in the parent compositor).
        backend.submit(Some(&[Rectangle::from_size(size)]))?;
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
    // Prune dead windows right after dispatch and before the flush: a
    // window destroyed by the client in this batch gets its foreign-toplevel
    // `closed` event queued in the same flush as any wl_display.sync the
    // client sent afterwards, so roundtrip-based clients observe it
    // deterministically (test: wlcs detects_toplevel_closed).
    state.prune_dead();
    display.flush_clients()?;
    Ok(())
}
