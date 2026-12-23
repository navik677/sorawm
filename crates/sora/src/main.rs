//! sora — a tiling Wayland compositor.
//!
//! Calloop-driven event loop with a nested (winit) backend: wlroots-style
//! dwindle tiling, animations, layer-shell, session lock, xdg-popup grabs,
//! IPC and pointer/keyboard input.

mod actions;
mod anim;
mod app;
mod config;
mod drag;
mod drm;
mod effects;
mod gestures;
mod idle;
mod idle_notify;
mod input;
mod ipc;
mod layout;
mod night;
mod overview;
mod render;
mod screencopy;
mod screens;
mod session_lock;
mod state;
mod switcher;
#[cfg(test)]
mod test_support;
mod touch;
mod xwayland;
mod zoom;
mod zwlr_toplevel;

use std::{
    os::fd::AsFd,
    sync::Arc,
    time::{Duration, Instant},
};

use calloop::{
    EventLoop, Interest, Mode, PostAction,
    generic::Generic,
    timer::{TimeoutAction, Timer},
};
use smithay::{
    backend::{renderer::gles::GlesRenderer, winit},
    desktop::PopupManager,
    input::SeatState,
    output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel},
    reexports::wayland_server::{Client, Display, ListeningSocket},
    utils::Size,
    wayland::{
        compositor::CompositorState,
        foreign_toplevel_list::ForeignToplevelListState,
        fractional_scale::FractionalScaleManagerState,
        idle_inhibit::IdleInhibitManagerState,
        output::OutputManagerState,
        selection::{
            data_device::DataDeviceState, ext_data_control,
            primary_selection::PrimarySelectionState, wlr_data_control,
        },
        session_lock::SessionLockManagerState,
        shell::{wlr_layer::WlrLayerShellState, xdg::XdgShellState},
        shm::ShmState,
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
    },
};

use app::App;
use state::{ClientState, Sora};

fn main() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    if let Err(err) = run() {
        let mut chain = err.to_string();
        let mut source = err.source();
        while let Some(cause) = source {
            chain.push_str(" <- ");
            chain.push_str(&cause.to_string());
            source = cause.source();
        }
        tracing::error!(error = %chain, "sora exited with an error");
        eprintln!("sora: fatal: {chain}");
        std::process::exit(1);
    }
}

fn config_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
                .join(".config")
        });
    base.join("sora").join("config.toml")
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let display: Display<Sora> = Display::new()?;
    let dh = display.handle();

    let config_path = config_path();
    let config = config::load_or_default(&config_path);
    let workspaces = config.workspaces;
    let config_mtime = config::mtime_of(&config_path);
    tracing::info!(
        path = %config_path.display(),
        workspaces,
        binds = config.binds.len(),
        autostart = config.autostart.len(),
        monitors = config.monitors.len(),
        window_rules = config.window_rules.len(),
        "config loaded"
    );

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "sora");
    let keyboard_cfg = &config.input.keyboard;
    let keyboard = seat.add_keyboard(
        smithay::input::keyboard::XkbConfig {
            rules: "",
            model: "",
            layout: &keyboard_cfg.layout,
            variant: &keyboard_cfg.variant,
            options: keyboard_cfg.options.clone(),
        },
        keyboard_cfg.repeat_delay,
        keyboard_cfg.repeat_rate,
    )?;
    let pointer = seat.add_pointer();

    let use_drm = std::env::args().any(|arg| arg == "--drm")
        || std::env::var("SORA_BACKEND").is_ok_and(|value| value == "drm");
    let (backend, winit_source, output, output_size) = if use_drm {
        let init = drm::init(&config)?;
        (
            app::RenderBackend::Drm(Box::new(init.backend)),
            None,
            init.output,
            init.output_size,
        )
    } else {
        let (winit_backend, winit_loop) = winit::init::<GlesRenderer>()?;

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
        let output_name = output.name();
        let monitor = config.monitor_for(&output_name).cloned();
        let configured_mode = monitor.as_ref().and_then(|m| match (m.width, m.height) {
            (Some(w), Some(h)) => Some(Size::from((w, h))),
            _ => None,
        });
        if let Some(size) = configured_mode {
            let _ = winit_backend.window().request_inner_size(
                smithay::reexports::winit::dpi::PhysicalSize::new(
                    size.w.max(1) as u32,
                    size.h.max(1) as u32,
                ),
            );
        }
        let scale = monitor
            .as_ref()
            .and_then(|m| m.scale)
            .unwrap_or_else(|| winit_backend.scale_factor());
        let refresh = monitor
            .as_ref()
            .and_then(|m| m.refresh)
            .map(|hz| (hz * 1000.0).round() as i32)
            .or_else(|| app::parent_refresh_mhz(&winit_backend))
            .unwrap_or(60_000);
        let mode = OutputMode {
            size: configured_mode.unwrap_or_else(|| winit_backend.window_size()),
            refresh,
        };
        let location = monitor
            .as_ref()
            .map(|m| smithay::utils::Point::from((m.x.unwrap_or(0), m.y.unwrap_or(0))));
        output.change_current_state(
            Some(mode),
            None,
            Some(smithay::output::Scale::Fractional(scale)),
            location,
        );
        output.set_preferred(mode);
        let output_size = Size::from((
            (winit_backend.window_size().w as f64 / scale).round() as i32,
            (winit_backend.window_size().h as f64 / scale).round() as i32,
        ));
        (
            app::RenderBackend::Winit(Box::new(winit_backend)),
            Some(winit_loop),
            output,
            output_size,
        )
    };
    let output_globals = vec![(output.clone(), output.create_global::<Sora>(&dh))];
    let _output_manager = OutputManagerState::new_with_xdg_output::<Sora>(&dh);
    let _idle_inhibit = IdleInhibitManagerState::new::<Sora>(&dh);
    // On-screen keyboards and `wtype`.
    smithay::wayland::virtual_keyboard::VirtualKeyboardManagerState::new::<Sora, _>(&dh, |_| true);
    let _gestures = smithay::wayland::pointer_gestures::PointerGesturesState::new::<Sora>(&dh);

    let listener = ListeningSocket::bind_auto("sora", 0..10)?;
    let wayland_display = listener
        .socket_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    tracing::info!(socket = ?listener.socket_name(), "sora listening for Wayland clients");

    let display_handle = dh.clone();
    let primary_selection_state = PrimarySelectionState::new::<Sora>(&dh);
    let wlr_data_control_state = wlr_data_control::DataControlState::new::<Sora, _>(
        &dh,
        Some(&primary_selection_state),
        |_| true,
    );
    let ext_data_control_state = ext_data_control::DataControlState::new::<Sora, _>(
        &dh,
        Some(&primary_selection_state),
        |_| true,
    );
    let xdg_activation_state = XdgActivationState::new::<Sora>(&dh);
    let fractional_scale_state = FractionalScaleManagerState::new::<Sora>(&dh);
    let viewporter_state = ViewporterState::new::<Sora>(&dh);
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
        zwlr_toplevel: crate::zwlr_toplevel::ZwlrToplevelState::new::<Sora>(&dh),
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
        output: output.clone(),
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
            smithay::wayland::keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitState::new::<Sora>(
                &dh,
            ),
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
        layouts: (0..workspaces)
            .map(|_| {
                let mut layout = crate::layout::Layout::new();
                let (gaps_in, gaps_out) = config.gaps();
                layout.set_gaps(gaps_in, gaps_out);
                layout.set_mode(config.layout);
                layout
            })
            .collect(),
        active_workspace: 0,
        focused: None,
        workspace_focus: vec![None; workspaces],
        next_window_id: 0,
        layout_dirty: true,
        layout_held: false,
        held_mods: 0,
        config,
        wayland_display,
        should_exit: false,
        output_size,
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
        last_tiling_zone: None,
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

    let mut state = state;
    state.nested = matches!(backend, app::RenderBackend::Winit(_));
    if state.nested {
        // To try several screens without having them: they share the window.
        let screens = std::env::var("SORA_NESTED_SCREENS").ok();
        let screens = screens.and_then(|count| count.parse::<usize>().ok());
        for index in 1..screens.unwrap_or(1).min(4) {
            let output = Output::new(
                format!("NESTED-{index}"),
                state.output.physical_properties(),
            );
            state.add_screen(output, state.output_size);
        }
        let mode = state.output.current_mode();
        let scale = render::output_scale(&state);
        if let Some(mode) = mode.filter(|_| !state.screens.is_empty()) {
            state.split_window(backend.window_size(), scale, mode.refresh);
        }
    }
    let start = Instant::now();
    let mut app = App {
        state,
        backend,
        display,
        pointer,
        ipc: None,
        config_path,
        config_mtime,
        config_dirty: false,
        watch_fallback: false,
        config_watcher: None,
        start,
        prev: start,
        render_debug: std::env::var_os("SORA_RENDER_DEBUG").is_some(),
        consumed_keys: std::collections::HashSet::new(),
        themed: None,
        animating: false,
    };

    let mut event_loop = EventLoop::<App>::try_new()?;
    let handle = event_loop.handle();

    if let app::RenderBackend::Drm(drm) = &mut app.backend
        && let Err(err) = drm.create_dmabuf_global(&mut app.state, &dh)
    {
        tracing::warn!(error = %err, "failed to create linux-dmabuf global");
    }

    if let Some(winit) = winit_source {
        // Winit backend source (window events + input).
        handle.insert_source(winit, |event, _, app: &mut App| {
            input::handle_winit_event(app, event);
        })?;
    } else if let app::RenderBackend::Drm(drm) = &mut app.backend {
        drm.install_sources(&handle)?;
        tracing::info!("DRM/libinput/session sources installed");
    }

    // Wayland client connections.
    handle.insert_source(
        Generic::new(listener, Interest::READ, Mode::Level),
        |_, listener, app: &mut App| {
            loop {
                match listener.accept() {
                    Ok(Some(stream)) => {
                        if let Err(err) = app
                            .display
                            .handle()
                            .insert_client(stream, Arc::new(ClientState::default()))
                        {
                            tracing::warn!(error = %err, "failed to accept client");
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        tracing::warn!(error = %err, "socket accept failed");
                        break;
                    }
                }
            }
            Ok(PostAction::Continue)
        },
    )?;

    // Wayland display descriptor: dispatch requests, prune dead windows, flush.
    let display_fd = app.display.as_fd().try_clone_to_owned()?;
    handle.insert_source(
        Generic::new(display_fd, Interest::READ, Mode::Level),
        |_, _, app: &mut App| {
            let App { state, display, .. } = app;
            display.dispatch_clients(state)?;
            // Prune dead windows between dispatch and flush so foreign
            // toplevel `closed` events are queued before any sync reply.
            state.prune_dead();
            display.flush_clients()?;
            Ok(PostAction::Continue)
        },
    )?;

    // IPC socket + subscriber connections.
    app.ipc = ipc::install(&handle);

    // Config file watcher (notify bridged through a calloop channel).
    let (watch_fallback, watcher) = app::install_config_watcher(&handle, &app.config_path);
    app.watch_fallback = watch_fallback;
    app.config_watcher = watcher;

    // 1 Hz calloop timer for housekeeping (utility eviction, popup cleanup,
    // fallback config polling).
    handle.insert_source(
        Timer::from_duration(Duration::from_secs(1)),
        |_, _, _: &mut App| TimeoutAction::ToDuration(Duration::from_secs(1)),
    )?;

    xwayland::start(&mut app, &handle);
    app::run_autostart(&app.state);
    if !app.state.nested {
        // Not installed next to a bare `sora --drm`: then sleep does not lock.
        input::spawn_command(
            "command -v sora-sleep-lock >/dev/null && exec sora-sleep-lock || true",
            &app.state.wayland_display,
            app.state.x_display,
        );
    }

    // Initial frame/layout before blocking for the first event.
    app.tick()?;

    loop {
        if app.state.should_exit {
            tracing::info!("exit requested");
            break;
        }
        // Only wake on a timer while animations are running; otherwise block
        // in epoll until a real event arrives.
        let timeout = if app.animating {
            Some(app.next_frame_in())
        } else {
            app.state
                .key_repeat
                .map(|(_, next)| next.saturating_duration_since(Instant::now()))
        };
        event_loop.dispatch(timeout, &mut app)?;
        if app.state.should_exit {
            tracing::info!("exit requested");
            break;
        }
        app.tick()?;
    }
    Ok(())
}
