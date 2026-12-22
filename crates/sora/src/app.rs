//! Shared compositor application state and per-dispatch tick.

use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use calloop::LoopHandle;
use notify::{RecommendedWatcher, Watcher};
use smithay::{
    backend::{renderer::gles::GlesRenderer, session::Session as _, winit::WinitGraphicsBackend},
    input::pointer::PointerHandle,
    reexports::wayland_server::Display,
    utils::{Physical, Size},
};

use sora_config::Scheme;

use crate::{config, input, ipc, render::render_frame, state::Sora};

/// Presentation backend selected at startup.
pub enum RenderBackend {
    Winit(Box<WinitGraphicsBackend<GlesRenderer>>),
    Drm(Box<crate::drm::DrmBackend>),
}

impl RenderBackend {
    pub fn scale_factor(&self) -> f64 {
        match self {
            RenderBackend::Winit(backend) => backend.scale_factor(),
            RenderBackend::Drm(backend) => backend.scale,
        }
    }

    pub fn window_size(&self) -> Size<i32, Physical> {
        match self {
            RenderBackend::Winit(backend) => backend.window_size(),
            RenderBackend::Drm(backend) => backend.mode_size,
        }
    }

    /// Refresh rate in millihertz of what the frames are shown on: the KMS
    /// mode, or the parent compositor's monitor under a nested window.
    pub fn refresh_mhz(&self) -> Option<i32> {
        match self {
            RenderBackend::Winit(backend) => parent_refresh_mhz(backend),
            RenderBackend::Drm(_) => None,
        }
    }

    pub fn request_inner_size(&self, width: i32, height: i32) {
        if let RenderBackend::Winit(backend) = self {
            let _ = backend.window().request_inner_size(
                smithay::reexports::winit::dpi::PhysicalSize::new(
                    width.max(1) as u32,
                    height.max(1) as u32,
                ),
            );
        }
    }
}

/// `None` until the parent has told which monitor the window is on.
pub fn parent_refresh_mhz(backend: &WinitGraphicsBackend<GlesRenderer>) -> Option<i32> {
    let refresh = backend
        .window()
        .current_monitor()?
        .refresh_rate_millihertz()?;
    i32::try_from(refresh).ok().filter(|refresh| *refresh > 0)
}

pub struct App {
    pub state: Sora,
    pub backend: RenderBackend,
    pub display: Display<Sora>,
    pub pointer: PointerHandle<Sora>,
    pub ipc: Option<ipc::IpcServer>,
    pub config_path: PathBuf,
    pub config_mtime: Option<SystemTime>,
    pub config_dirty: bool,
    pub watch_fallback: bool,
    pub config_watcher: Option<RecommendedWatcher>,
    pub start: Instant,
    pub prev: Instant,
    pub render_debug: bool,
    pub consumed_keys: HashSet<u32>,
    /// What the colours were last made for: the scheme and `Config::look`.
    pub themed: Option<(Option<Scheme>, String)>,
    pub animating: bool,
}

impl App {
    /// Time left until the next animation frame is due, at the output's
    /// refresh rate.
    pub fn next_frame_in(&self) -> Duration {
        (self.prev + self.frame_interval()).saturating_duration_since(Instant::now())
    }

    fn frame_interval(&self) -> Duration {
        let refresh = self
            .state
            .output
            .current_mode()
            .map_or(60_000, |mode| mode.refresh)
            .clamp(24_000, 1_000_000);
        Duration::from_secs_f64(1000.0 / refresh as f64)
    }

    /// Runs one compositor tick after events were dispatched: handles pending
    /// housekeeping, config reloads, animations, layout and rendering.
    pub fn tick(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let now = Instant::now();
        // After an idle period the time since the last tick says nothing about
        // the animation that starts now: it would skip its beginning.
        let dt = if self.animating {
            (now - self.prev).as_secs_f64().min(0.05)
        } else {
            self.frame_interval().as_secs_f64()
        };
        self.prev = now;

        self.state.prune_dead();
        self.state.popup_manager.cleanup();
        self.state.cleanup_popup_grab();
        self.state.tick_idle_notify();

        // Key and button releases are not delivered to an inactive session.
        if let RenderBackend::Drm(drm) = &self.backend
            && !drm.session.is_active()
        {
            self.state.key_repeat = None;
            self.state.end_drag();
            self.state.switcher_cancel();
            self.state.swallowed_buttons.clear();
        }
        crate::input::tick_key_repeat(&mut self.state);

        self.state.lock_surfaces.retain(|surface| surface.alive());

        if let Some(vt) = self.state.pending_vt.take()
            && let RenderBackend::Drm(drm) = &mut self.backend
            && let Err(err) = drm.session.change_vt(vt)
        {
            tracing::warn!(?err, vt, "VT switch failed");
        }

        if self.config_dirty {
            self.config_dirty = false;
            let _ = self.reload_config();
        } else if self.watch_fallback {
            let mtime = config::mtime_of(&self.config_path);
            if mtime != self.config_mtime {
                self.config_mtime = mtime;
                let _ = self.reload_config();
            }
        }
        self.follow_theme_mode();
        self.state.tick_night();

        self.follow_parent_refresh();
        if let RenderBackend::Drm(drm) = &mut self.backend {
            drm.follow_mode(&mut self.state);
        }
        self.state.step_animations(dt);

        if self.state.evict_utility_windows() {
            self.state.layout_dirty = true;
        }

        self.state.update_workarea();
        self.state.refresh_pointer_focus();
        // The layout pass may have started new motions.
        self.animating = self.state.animating();

        match &mut self.backend {
            RenderBackend::Winit(backend) => {
                render_frame(&mut self.state, backend, self.start, self.render_debug)?;
            }
            RenderBackend::Drm(backend) => {
                // Losing DRM master on a VT switch or a rejected commit is
                // transient: keep the session alive. Damage stays pending, so
                // the next event or the 1 Hz housekeeping timer retries.
                if let Err(err) = crate::drm::render_frame(
                    &mut self.state,
                    backend,
                    self.start,
                    self.render_debug,
                ) {
                    tracing::warn!(error = %err, "drm frame failed, will retry");
                }
            }
        }

        // Flush queued Wayland events (frame callbacks, configures, ...).
        self.display.flush_clients()?;
        self.state.update_keyboard_line();
        if let Some(ipc) = &self.ipc {
            ipc.broadcast(&self.state);
        }
        Ok(())
    }

    /// A nested window learns its monitor only after it is shown, and may be
    /// moved to a different one later.
    fn follow_parent_refresh(&mut self) {
        if !matches!(self.backend, RenderBackend::Winit(_)) {
            return;
        }
        let refresh = crate::render::output_refresh_mhz(&self.state, self.backend.refresh_mhz());
        let output = &self.state.output;
        if let Some(mode) = output.current_mode()
            && mode.refresh != refresh
        {
            tracing::info!(refresh, "output refresh rate changed");
            let mode = smithay::output::Mode { refresh, ..mode };
            output.change_current_state(Some(mode), None, None, None);
        }
    }

    /// Has the colours and the wallpaper made anew when day turns into night, or
    /// when a setting they depend on has changed.
    fn follow_theme_mode(&mut self) {
        let config = &self.state.config;
        let scheme = config.theme_mode.map(|mode| mode.now());
        if let Some((old, look)) = &self.themed
            && (*old, look) == (scheme, &config.look)
        {
            return;
        }
        let first = self.themed.is_none();
        self.themed = Some((scheme, config.look.clone()));
        // Without a mode the autostart alone decides whether there is a wallpaper.
        if !first || scheme.is_some() {
            crate::input::spawn_command(
                "exec sora-wallpaper restore",
                &self.state.wayland_display,
                self.state.x_display,
            );
        }
    }

    /// `gamemode on`: no effects, no sleep, until it is switched off.
    pub fn set_game_mode(&mut self, on: bool) -> Result<(), String> {
        if self.state.game_mode == on {
            return Ok(());
        }
        self.state.game_mode = on;
        self.state.set_awake(on);
        self.reload_config().inspect_err(|_| {
            // The file is broken: the effects can at least be switched off.
            if on {
                self.state.config.without_effects();
            }
        })
    }

    /// The display, for settings.
    pub fn output_line(&self) -> String {
        let output = &self.state.output;
        let mode = output.current_mode();
        let size = mode.map_or((0, 0).into(), |mode| mode.size);
        let refresh = mode.map_or(0, |mode| mode.refresh);
        let rates = match &self.backend {
            RenderBackend::Drm(drm) => drm.refresh_rates(),
            RenderBackend::Winit(_) => vec![refresh],
        };
        let hz = |rate: i32| format!("{:.3}", rate as f64 / 1000.0);
        format!(
            "output name={} size={}x{} scale={} refresh={} rates={}",
            output.name(),
            size.w,
            size.h,
            output.current_scale().fractional_scale(),
            hz(refresh),
            rates.into_iter().map(hz).collect::<Vec<_>>().join(",")
        )
    }

    /// Fails when the file cannot be used; the old settings stay.
    pub fn reload_config(&mut self) -> Result<(), String> {
        // A typo or a half-written save must not reset the running session to
        // the defaults (that would also merge workspaces above the default).
        let new_config = match config::load(&self.config_path) {
            Ok(config) => config,
            Err(err) if self.config_path.exists() => {
                tracing::warn!(error = %err, "config: reload failed, keeping current settings");
                return Err(err);
            }
            Err(_) => config::default_config(),
        };
        let mut new_config = new_config;
        if self.state.game_mode {
            new_config.without_effects();
        }
        // A new colour or gap must not undo what was switched at runtime.
        let old = std::mem::replace(&mut self.state.config, new_config);
        if old.night.mode != self.state.config.night.mode {
            self.state.night.chosen = None;
        }
        if old.night != self.state.config.night {
            self.state.full_damage = true;
        }
        let gap = self.state.config.gap;
        let (gaps_in, gaps_out) = self.state.config.gaps();
        let workspaces = self.state.config.workspaces;
        self.state.set_workspace_count(workspaces);
        let default_mode = self.state.config.layout;
        for layout in &mut self.state.layouts {
            layout.set_gaps(gaps_in, gaps_out);
            if old.layout != default_mode {
                layout.set_mode(default_mode);
            }
        }

        // Update the XKB keymap in place.
        let keyboard_cfg = self.state.config.input.keyboard.clone();
        let keyboard = self.state.keyboard.clone();
        if old.input.keyboard != keyboard_cfg
            && let Err(err) = keyboard.set_xkb_config(
                &mut self.state,
                smithay::input::keyboard::XkbConfig {
                    rules: "",
                    model: "",
                    layout: &keyboard_cfg.layout,
                    variant: &keyboard_cfg.variant,
                    options: keyboard_cfg.options.clone(),
                },
            )
        {
            tracing::warn!(error = ?err, "failed to apply xkb config");
        }

        // Apply monitor settings (scale, refresh, size, position).
        let output_name = self.state.output.name();
        if let Some(monitor) = self.state.config.monitor_for(&output_name).cloned() {
            let output = self.state.output.clone();
            let scale = monitor.scale.unwrap_or_else(|| self.backend.scale_factor());
            let mut refresh =
                crate::render::output_refresh_mhz(&self.state, self.backend.refresh_mhz());
            if let (Some(w), Some(h)) = (monitor.width, monitor.height) {
                self.backend.request_inner_size(w, h);
            }
            // Advertise what is really presented. The nested window reports a
            // granted resize through `Resized`, the DRM backend a new mode in
            // `follow_mode`.
            let mode_size = self.backend.window_size();
            if let RenderBackend::Drm(_) = &self.backend
                && let Some(mode) = output.current_mode()
            {
                refresh = mode.refresh;
            }
            self.state.set_xwayland_scale(scale);
            output.change_current_state(
                Some(smithay::output::Mode {
                    size: mode_size,
                    refresh,
                }),
                None,
                Some(smithay::output::Scale::Fractional(scale)),
                Some(smithay::utils::Point::from((
                    monitor.x.unwrap_or(0),
                    monitor.y.unwrap_or(0),
                ))),
            );
            {
                let size = self.backend.window_size();
                self.state.output_size = smithay::utils::Size::from((
                    (size.w as f64 / scale).round() as i32,
                    (size.h as f64 / scale).round() as i32,
                ));
            }
            if self.state.locked {
                self.state.resize_lock_surfaces();
            }
            if let RenderBackend::Drm(drm) = &mut self.backend {
                drm.scale = scale;
            }
            if let RenderBackend::Winit(_) = &self.backend {
                // winit window resize is handled by the Resized event.
            }
        }

        if let RenderBackend::Drm(drm) = &mut self.backend {
            drm.mode_dirty = true;
            if old.input.touchpad != self.state.config.input.touchpad {
                for device in &mut drm.devices {
                    crate::input::configure_libinput_device(&self.state, device);
                }
            }
        }
        self.state.update_touch();
        self.state.layout_dirty = true;
        self.state.full_damage = true;
        tracing::info!(gap, workspaces, "config reloaded");
        Ok(())
    }
}

/// Installs a `notify` file watcher for the config directory, bridged into
/// calloop via a channel. Returns the watcher handle (keep it alive) and
/// whether the mtime fallback is needed.
pub fn install_config_watcher(
    handle: &LoopHandle<'static, App>,
    config_path: &std::path::Path,
) -> (bool, Option<RecommendedWatcher>) {
    let (tx, rx) = calloop::channel::channel::<()>();
    if handle
        .insert_source(rx, |event, _, app: &mut App| match event {
            calloop::channel::Event::Msg(()) => app.config_dirty = true,
            calloop::channel::Event::Closed => app.watch_fallback = true,
        })
        .is_err()
    {
        return (true, None);
    }
    let dir = config_path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res
            && !event.kind.is_access()
        {
            let _ = tx.send(());
        }
    });
    let mut watcher = match watcher {
        Ok(watcher) => watcher,
        Err(err) => {
            tracing::warn!(error = %err, "config watcher unavailable, falling back to polling");
            return (true, None);
        }
    };
    if let Err(err) = watcher.watch(&dir, notify::RecursiveMode::NonRecursive) {
        tracing::warn!(error = %err, dir = %dir.display(), "config watch failed, falling back to polling");
        return (true, None);
    }
    (false, Some(watcher))
}

/// Spawns all configured autostart commands once.
pub fn run_autostart(state: &Sora) {
    for command in &state.config.autostart {
        input::spawn_command(command, &state.wayland_display, state.x_display);
    }
}
