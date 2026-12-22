//! Shared compositor application state and per-dispatch tick.

use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use calloop::LoopHandle;
use notify::{RecommendedWatcher, Watcher};
use smithay::{
    backend::{renderer::gles::GlesRenderer, winit::WinitGraphicsBackend},
    input::pointer::PointerHandle,
    reexports::wayland_server::{Client, Display},
    utils::{Physical, Size},
    wayland::session_lock::SessionLockHandler,
};

use crate::{config, input, ipc, render::render_frame, state::Sora};

pub const FRAME_INTERVAL: Duration = Duration::from_millis(16);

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

pub struct App {
    pub state: Sora,
    pub backend: RenderBackend,
    pub display: Display<Sora>,
    pub pointer: PointerHandle<Sora>,
    pub clients: Vec<Client>,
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
    pub animating: bool,
}

impl App {
    /// Runs one compositor tick after events were dispatched: handles pending
    /// housekeeping, config reloads, animations, layout and rendering.
    pub fn tick(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let now = Instant::now();
        let dt = (now - self.prev).as_secs_f64().min(0.05);
        self.prev = now;

        self.state.prune_dead();
        self.state.popup_manager.cleanup();
        self.state.cleanup_popup_grab();

        // Auto-unlock if the lock client died: no lock surface left alive.
        if self.state.locked && self.state.lock_surfaces_seen {
            self.state.lock_surfaces.retain(|ls| ls.alive());
            if self.state.lock_surfaces.is_empty() {
                self.state.unlock();
            }
        }

        if self.config_dirty {
            self.config_dirty = false;
            self.reload_config();
        } else if self.watch_fallback {
            let mtime = config::mtime_of(&self.config_path);
            if mtime != self.config_mtime {
                self.config_mtime = mtime;
                self.reload_config();
            }
        }

        // Advance animations; keep rendering while any spring moves.
        let mut animating = false;
        for entry in self.state.windows.iter_mut() {
            if entry.alpha.step(dt) {
                entry.dirty = true;
                self.state.full_damage = true;
                animating = true;
            }
        }
        if let Some(anim) = &mut self.state.ws_anim {
            if anim.spring.step(dt) {
                self.state.full_damage = true;
                animating = true;
            } else {
                self.state.ws_anim = None;
                self.state.full_damage = true;
            }
        }
        self.animating = animating;

        if self.state.evict_utility_windows() {
            self.state.layout_dirty = true;
        }

        if self.state.layout_dirty {
            self.state.layout_dirty = false;
            let output = self.state.output.clone();
            let mut map = smithay::desktop::layer_map_for_output(&output);
            map.arrange();
            let zone = map.non_exclusive_zone();
            tracing::debug!(?zone, "tiling zone");
            self.state.last_tiling_zone = Some(zone);
            self.state
                .apply_layout(smithay::utils::Rectangle::new(zone.loc, zone.size));
        }

        match &mut self.backend {
            RenderBackend::Winit(backend) => {
                render_frame(&mut self.state, backend, self.start, self.render_debug)?;
            }
            RenderBackend::Drm(backend) => {
                crate::drm::render_frame(&mut self.state, backend, self.start, self.render_debug)?;
            }
        }

        // Flush queued Wayland events (frame callbacks, configures, ...).
        self.display.flush_clients()?;
        if let Some(ipc) = &self.ipc {
            ipc.broadcast(&self.state);
        }
        Ok(())
    }

    fn reload_config(&mut self) {
        let new_config = config::load_or_default(&self.config_path);
        self.state.config = new_config;
        let gap = self.state.config.gap;
        let workspaces = self.state.config.workspaces;
        self.state.set_workspace_count(workspaces);
        for layout in &mut self.state.layouts {
            layout.set_gap(gap);
        }

        // Update the XKB keymap in place.
        let keyboard_cfg = self.state.config.input.keyboard.clone();
        let keyboard = self.state.keyboard.clone();
        if let Err(err) = keyboard.set_xkb_config(
            &mut self.state,
            smithay::input::keyboard::XkbConfig {
                rules: "",
                model: "",
                layout: &keyboard_cfg.layout,
                variant: &keyboard_cfg.variant,
                options: keyboard_cfg.options.clone(),
            },
        ) {
            tracing::warn!(error = ?err, "failed to apply xkb config");
        }

        // Apply monitor settings (scale, refresh, size, position).
        let output_name = self.state.output.name();
        if let Some(monitor) = self.state.config.monitor_for(&output_name).cloned() {
            let output = self.state.output.clone();
            let scale = monitor.scale.unwrap_or_else(|| self.backend.scale_factor());
            let refresh = monitor
                .refresh
                .map(|hz| (hz * 1000.0).round() as i32)
                .unwrap_or(60_000);
            if let (Some(w), Some(h)) = (monitor.width, monitor.height) {
                self.backend.request_inner_size(w, h);
            }
            let mode_size = match (monitor.width, monitor.height) {
                (Some(w), Some(h)) => smithay::utils::Size::from((w, h)),
                _ => self.backend.window_size(),
            };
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
            if let RenderBackend::Drm(drm) = &mut self.backend {
                drm.scale = scale;
                drm.mode_size = mode_size;
            }
            if let RenderBackend::Winit(_) = &self.backend {
                // winit window resize is handled by the Resized event.
            }
        }

        self.state.layout_dirty = true;
        self.state.full_damage = true;
        tracing::info!(gap, workspaces, "config reloaded");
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
        input::spawn_command(command, &state.wayland_display);
    }
}
