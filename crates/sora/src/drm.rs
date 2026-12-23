//! Native DRM/KMS + libinput backend for a real login session.
//!
//! Single-GPU path using libseat/logind, GBM/EGL through smithay's
//! `GbmGlesBackend`, DrmOutputManager scanout (one `Head` for each display) and
//! libinput for keyboard/pointer input. Selected with `SORA_BACKEND=drm` or `--drm`.

use std::time::{Duration, Instant};

use calloop::LoopHandle;
use smithay::{
    backend::{
        allocator::{
            Fourcc,
            format::FormatSet,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmDeviceNotifier, DrmEvent, DrmNode, NodeType,
            compositor::FrameFlags,
            exporter::gbm::GbmFramebufferExporter,
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
        },
        egl::context::ContextPriority,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{
            gles::GlesRenderer,
            multigpu::{GpuManager, gbm::GbmGlesBackend},
        },
        session::{
            Event as SessionEvent, Session,
            libseat::{LibSeatSession, LibSeatSessionNotifier},
        },
        udev::{UdevBackend, UdevEvent, primary_gpu},
    },
    output::{Mode as OutputMode, Output, PhysicalProperties, Scale as OutputScale, Subpixel},
    reexports::{
        drm::control::{Device as _, Mode as DrmMode, ModeFlags, ModeTypeFlags, connector, crtc},
        input::Libinput,
        rustix::fs::OFlags,
        wayland_server::DisplayHandle,
    },
    utils::{DeviceFd, Logical, Size},
    wayland::dmabuf::DmabufFeedbackBuilder,
};

use crate::{
    App,
    app::RenderBackend,
    config::Config,
    input,
    render::{self, SoraRenderElement},
    state::Sora,
};

type GbmBackend = GbmGlesBackend<GlesRenderer, DrmDeviceFd>;
type DrmOutputManagerType = DrmOutputManager<
    GbmAllocator<DrmDeviceFd>,
    GbmFramebufferExporter<DrmDeviceFd>,
    (),
    DrmDeviceFd,
>;
type DrmOutputType =
    DrmOutput<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// Calloop event sources that must be inserted once `App` exists.
pub struct DrmSources {
    pub device: DrmDeviceNotifier,
    pub session: LibSeatSessionNotifier,
    pub libinput: LibinputInputBackend,
}

/// One display with the CRTC that drives it.
struct Head {
    /// The screen it shows.
    screen: Output,
    output: DrmOutputType,
    crtc: crtc::Handle,
    connector: connector::Handle,
    /// The settings may want another mode.
    mode_dirty: bool,
    frame_pending: bool,
    /// The display was turned off; the next frame turns it on.
    dark: bool,
    /// Unplugged, but the only one: kept without drawing until there is another.
    lost: bool,
}

/// A wish to look which displays are plugged in.
#[derive(Clone, Copy)]
struct Rescan {
    /// Ask the displays, not the kernel.
    probe: bool,
    since: Instant,
}

impl Rescan {
    /// So long frames that are on their way are waited for. One to a display that
    /// was pulled out may never arrive.
    const PATIENCE: Duration = Duration::from_millis(300);

    fn new(probe: bool) -> Self {
        Self {
            probe,
            since: Instant::now(),
        }
    }

    fn waits(&self) -> bool {
        self.since.elapsed() < Self::PATIENCE
    }
}

/// Live DRM backend state kept in `App`.
pub struct DrmBackend {
    pub gpus: GpuManager<GbmBackend>,
    pub render_node: DrmNode,
    pub output_manager: DrmOutputManagerType,
    heads: Vec<Head>,
    pub libinput: Libinput,
    /// Plugged in input devices, to configure them again.
    pub devices: Vec<smithay::reexports::input::Device>,
    /// Look which displays are plugged in.
    rescan: Option<Rescan>,
    /// Kept for VT switching.
    pub session: LibSeatSession,
    pub sources: Option<DrmSources>,
    pub active: bool,
}

/// Result of DRM initialization: backend + the output protocol object.
pub struct DrmInit {
    pub backend: DrmBackend,
    pub output: Output,
    pub output_size: Size<i32, Logical>,
}

/// Picks a mode from `(width, height, millihertz, preferred)` candidates.
///
/// The configured resolution wins if the panel has it, else the preferred one.
/// Panels often prefer their 60 Hz mode, so without a configured rate the
/// fastest one is taken.
fn pick_mode(
    modes: &[(i32, i32, i32, bool)],
    wanted_size: Option<(i32, i32)>,
    wanted_hz: Option<f64>,
) -> Option<usize> {
    let has = |size: &(i32, i32)| modes.iter().any(|mode| (mode.0, mode.1) == *size);
    let size = wanted_size.filter(has).or_else(|| {
        let mode = modes.iter().find(|mode| mode.3).or(modes.first())?;
        Some((mode.0, mode.1))
    })?;
    modes
        .iter()
        .enumerate()
        .filter(|(_, mode)| (mode.0, mode.1) == size)
        .min_by_key(|(_, mode)| match wanted_hz {
            Some(hz) => ((hz * 1000.0).round() as i64 - mode.2 as i64).abs(),
            None => -(mode.2 as i64),
        })
        .map(|(index, _)| index)
}

fn connector_name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// The mode the settings ask for. The connector must have one.
fn configured_mode(info: &connector::Info, config: &Config) -> DrmMode {
    let candidates: Vec<_> = info
        .modes()
        .iter()
        .map(|mode| {
            let wl_mode = OutputMode::from(*mode);
            // Interlaced modes count fields, not frames: never choose one
            // for its rate.
            let interlaced = mode.flags().contains(ModeFlags::INTERLACE);
            let refresh = if interlaced { 1 } else { wl_mode.refresh };
            let preferred = mode.mode_type().contains(ModeTypeFlags::PREFERRED);
            (wl_mode.size.w, wl_mode.size.h, refresh, preferred)
        })
        .collect();
    // A "*" rule describes the nested window in the shipped configs, so
    // only a rule that names the connector may change its mode.
    let name = connector_name(info);
    let monitor = config
        .monitor_for(&name)
        .filter(|monitor| monitor.name.eq_ignore_ascii_case(&name));
    let wanted_size = monitor.and_then(|monitor| monitor.width.zip(monitor.height));
    let wanted_hz = monitor.and_then(|monitor| monitor.refresh);
    info.modes()[pick_mode(&candidates, wanted_size, wanted_hz).unwrap_or(0)]
}

/// The displays that are plugged in and have a mode.
fn connected(device: &DrmDevice, probe: bool) -> Result<Vec<connector::Info>, String> {
    let resources = device
        .resource_handles()
        .map_err(|err| format!("drm resource_handles: {err}"))?;
    Ok((resources.connectors().iter())
        .filter_map(|handle| device.get_connector(*handle, probe).ok())
        .filter(|info| info.state() == connector::State::Connected && !info.modes().is_empty())
        .collect())
}

/// A CRTC for the display that no other one uses: the one it has, else any that fits.
fn free_crtc(
    device: &DrmDevice,
    info: &connector::Info,
    used: &[crtc::Handle],
) -> Option<crtc::Handle> {
    let resources = device.resource_handles().ok()?;
    let encoders: Vec<_> = (info.encoders().iter())
        .filter_map(|encoder| device.get_encoder(*encoder).ok())
        .collect();
    let now = encoders.iter().filter_map(|encoder| encoder.crtc());
    let fitting =
        (encoders.iter()).flat_map(|encoder| resources.filter_crtcs(encoder.possible_crtcs()));
    now.chain(fitting).find(|crtc| !used.contains(crtc))
}

/// The screen a display becomes, in the mode the settings ask for.
fn screen_of(info: &connector::Info, mode: DrmMode, config: &Config) -> Output {
    let name = connector_name(info);
    let scale = config
        .monitor_for(&name)
        .and_then(|monitor| monitor.scale)
        .unwrap_or(1.0);
    let (w, h) = info.size().unwrap_or((0, 0));
    let output = Output::new(
        name,
        PhysicalProperties {
            size: (w as i32, h as i32).into(),
            subpixel: Subpixel::Unknown,
            make: "sora".to_string(),
            model: "drm".to_string(),
        },
    );
    let wl_mode = OutputMode::from(mode);
    output.change_current_state(
        Some(wl_mode),
        None,
        Some(OutputScale::Fractional(scale)),
        None,
    );
    output.set_preferred(wl_mode);
    output
}

/// Initializes libseat, the primary DRM device, GBM/EGL rendering and output.
pub fn init(config: &Config) -> Result<DrmInit, Box<dyn std::error::Error>> {
    tracing::info!("initializing DRM/libinput session backend");
    let (mut session, session_notifier) =
        LibSeatSession::new().map_err(|err| format!("libseat session failed: {err}"))?;
    let seat_name = session.seat();
    tracing::info!(seat = %seat_name, active = session.is_active(), "libseat session opened");
    let path =
        primary_gpu(&seat_name)?.ok_or_else(|| format!("no DRM GPU found on seat {seat_name}"))?;
    tracing::info!(device = %path.display(), seat = %seat_name, "opening DRM device");

    let fd = session
        .open(
            &path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
        )
        .map_err(|err| format!("libseat open {}: {err}", path.display()))?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm_device, device_notifier) =
        DrmDevice::new(fd.clone(), true).map_err(|err| format!("DrmDevice::new: {err}"))?;
    let gbm = GbmDevice::new(fd.clone()).map_err(|err| format!("GbmDevice::new: {err}"))?;
    let node = DrmNode::from_path(&path)?;
    let render_node = node
        .node_with_type(NodeType::Render)
        .and_then(Result::ok)
        .unwrap_or(node);
    tracing::info!(?render_node, "DRM render node");

    let mut gpus = GpuManager::new(
        GbmGlesBackend::<GlesRenderer, DrmDeviceFd>::with_context_priority(ContextPriority::High),
    )
    .map_err(|err| format!("gpu manager init: {err:?}"))?;
    gpus.as_mut()
        .add_node(render_node, gbm.clone())
        .map_err(|err| format!("failed to add gbm render node: {err}"))?;

    let (connector_info, crtc) = connected(&drm_device, true)?
        .into_iter()
        .find_map(|info| free_crtc(&drm_device, &info, &[]).map(|crtc| (info, crtc)))
        .ok_or("no connected DRM connector with a usable CRTC")?;
    let drm_mode = configured_mode(&connector_info, config);
    let output = screen_of(&connector_info, drm_mode, config);

    let allocator = GbmAllocator::new(
        gbm.clone(),
        GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
    );
    let framebuffer_exporter = GbmFramebufferExporter::new(gbm.clone(), Some(render_node));

    // All modifiers: the GPU that renders also scans out. Restricting this to
    // `Linear` makes compositing about five times slower on Intel, too slow
    // for 120 Hz at 2880x1800.
    let render_formats: FormatSet = {
        let mut renderer = gpus
            .single_renderer(&render_node)
            .map_err(|err| format!("renderer init: {err:?}"))?;
        renderer
            .as_mut()
            .egl_context()
            .dmabuf_render_formats()
            .clone()
    };
    let color_formats = [
        Fourcc::Abgr2101010,
        Fourcc::Argb2101010,
        Fourcc::Abgr8888,
        Fourcc::Argb8888,
    ];
    let mut output_manager = DrmOutputManager::new(
        drm_device,
        allocator,
        framebuffer_exporter,
        Some(gbm),
        color_formats.iter().copied(),
        render_formats,
    );
    let mut renderer = gpus
        .single_renderer(&render_node)
        .map_err(|err| format!("renderer init: {err:?}"))?;
    let render_elements: DrmOutputRenderElements<_, SoraRenderElement> =
        DrmOutputRenderElements::new();
    let gles: &mut GlesRenderer = renderer.as_mut();
    let drm_output = output_manager
        .initialize_output(
            crtc,
            drm_mode,
            &[connector_info.handle()],
            &output,
            None,
            gles,
            &render_elements,
        )
        .map_err(|err| format!("failed to initialize DRM output: {err:?}"))?;
    drop(renderer);

    let mut libinput_context =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput_context
        .udev_assign_seat(&seat_name)
        .map_err(|_| format!("libinput udev_assign_seat({seat_name}) failed"))?;
    tracing::info!(seat = %seat_name, "libinput assigned to seat");
    let libinput_backend = LibinputInputBackend::new(libinput_context.clone());

    let output_size = crate::screens::logical_size(&output);
    tracing::info!(output = %output.name(), mode = ?output.current_mode(), ?crtc, "DRM output ready");

    Ok(DrmInit {
        backend: DrmBackend {
            gpus,
            render_node,
            output_manager,
            heads: vec![Head {
                screen: output.clone(),
                output: drm_output,
                crtc,
                connector: connector_info.handle(),
                mode_dirty: false,
                frame_pending: false,
                dark: false,
                lost: false,
            }],
            libinput: libinput_context,
            devices: Vec::new(),
            // The other displays, once there is a compositor to put them in.
            rescan: Some(Rescan::new(false)),
            sources: Some(DrmSources {
                device: device_notifier,
                session: session_notifier,
                libinput: libinput_backend,
            }),
            active: session.is_active(),
            session,
        },
        output,
        output_size,
    })
}

impl DrmBackend {
    /// Creates the linux-dmabuf global so GPU clients (kitty, Quickshell/Qt,
    /// browsers) allocate and render their buffers on the GPU instead of
    /// falling back to software wl_shm.
    pub fn create_dmabuf_global(
        &mut self,
        state: &mut Sora,
        dh: &DisplayHandle,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use smithay::backend::renderer::ImportDma;
        let formats = {
            let mut renderer = self
                .gpus
                .single_renderer(&self.render_node)
                .map_err(|err| format!("dmabuf renderer init: {err:?}"))?;
            let gles: &mut GlesRenderer = renderer.as_mut();
            gles.dmabuf_formats()
        };
        let feedback = DmabufFeedbackBuilder::new(self.render_node.dev_id(), formats.clone())
            .build()
            .map_err(|err| format!("dmabuf feedback: {err}"))?;
        let global = state
            .dmabuf_state
            .create_global_with_default_feedback::<Sora>(dh, &feedback);
        state.dmabuf_global = Some(global);
        state.dmabuf_node = Some(self.render_node);
        state.dmabuf_formats = Some(formats);
        tracing::info!("linux-dmabuf global created (GPU client buffers enabled)");
        Ok(())
    }

    /// The settings changed: other modes, other screens.
    pub fn settings_changed(&mut self) {
        for head in &mut self.heads {
            head.mode_dirty = true;
        }
        self.rescan.get_or_insert_with(|| Rescan::new(false));
    }

    /// Makes a screen for every display that was plugged in, and takes away those
    /// that are gone. Waits for frames that are on their way.
    pub fn follow_displays(&mut self, state: &mut Sora) {
        let Some(rescan) = self.rescan.filter(|_| self.active) else {
            return;
        };
        if rescan.waits() && self.heads.iter().any(|head| head.frame_pending) {
            return;
        }
        self.rescan = None;
        let found = match connected(self.output_manager.device(), rescan.probe) {
            Ok(found) => found,
            Err(err) => {
                tracing::warn!(err, "displays not read");
                return;
            }
        };
        // Screens the settings left no workspace for.
        self.heads
            .retain(|head| state.outputs().any(|output| *output == head.screen));
        let plugged = |head: &Head| found.iter().any(|info| info.handle() == head.connector);
        let mut changed = false;
        // Back again, maybe as another display: set up like a new one.
        for head in self.heads.iter_mut().filter(|head| head.lost) {
            if plugged(head) {
                head.lost = false;
                head.frame_pending = false;
                head.mode_dirty = true;
                changed = true;
            }
        }
        // New ones first: the last screen can only go when there is another.
        for info in &found {
            if self
                .heads
                .iter()
                .any(|head| head.connector == info.handle())
            {
                continue;
            }
            match self.add_head(info, state) {
                Ok(true) => changed = true,
                Ok(false) => tracing::info!("no workspace left for another screen"),
                Err(err) => tracing::warn!(err, name = connector_name(info), "display not used"),
            }
        }
        self.heads.retain_mut(|head| {
            if plugged(head) {
                return true;
            }
            if head.lost {
                return true;
            }
            changed = true;
            head.lost = !state.remove_screen(&head.screen);
            if head.lost
                && let Err(err) = head.output.with_compositor(|compositor| compositor.clear())
            {
                // Off, so that the first frame after its return turns it on again.
                tracing::warn!(?err, "the last display was not turned off");
            }
            head.lost
        });
        if changed {
            state.arrange_screens();
            state.each_screen(|state| {
                state.layout_dirty = true;
                state.full_damage = true;
            });
        }
    }

    /// False: every workspace is on a screen already.
    fn add_head(&mut self, info: &connector::Info, state: &mut Sora) -> Result<bool, String> {
        let used: Vec<_> = self.heads.iter().map(|head| head.crtc).collect();
        let crtc =
            free_crtc(self.output_manager.device(), info, &used).ok_or("no CRTC is left for it")?;
        let mode = configured_mode(info, &state.config);
        let screen = screen_of(info, mode, &state.config);
        if !state.add_screen(screen.clone(), crate::screens::logical_size(&screen)) {
            return Ok(false);
        }
        let mut renderer = match self.gpus.single_renderer(&self.render_node) {
            Ok(renderer) => renderer,
            Err(err) => {
                state.remove_screen(&screen);
                return Err(format!("no renderer: {err:?}"));
            }
        };
        let gles: &mut GlesRenderer = renderer.as_mut();
        let elements: DrmOutputRenderElements<_, SoraRenderElement> =
            DrmOutputRenderElements::new();
        let made = self.output_manager.initialize_output(
            crtc,
            mode,
            &[info.handle()],
            &screen,
            None,
            gles,
            &elements,
        );
        match made {
            Ok(output) => self.heads.push(Head {
                screen,
                output,
                crtc,
                connector: info.handle(),
                mode_dirty: false,
                frame_pending: false,
                dark: false,
                lost: false,
            }),
            Err(err) => {
                state.remove_screen(&screen);
                return Err(format!("{err:?}"));
            }
        }
        Ok(true)
    }

    /// Changes the modes when the settings ask for others. Waits for a frame
    /// that is on its way to the screen.
    pub fn follow_mode(&mut self, state: &mut Sora) {
        if !self.active {
            return;
        }
        let mut changed = false;
        for head in &mut self.heads {
            if !head.mode_dirty || head.frame_pending || head.lost {
                continue;
            }
            head.mode_dirty = false;
            let device = self.output_manager.device();
            let info = match device.get_connector(head.connector, false) {
                Ok(info) if !info.modes().is_empty() => info,
                _ => continue,
            };
            let mode = configured_mode(&info, &state.config);
            let wl_mode = OutputMode::from(mode);
            if head.screen.current_mode() == Some(wl_mode) {
                continue;
            }
            let mut renderer = match self.gpus.single_renderer(&self.render_node) {
                Ok(renderer) => renderer,
                Err(err) => {
                    tracing::warn!(?err, "mode not changed: no renderer");
                    return;
                }
            };
            let gles: &mut GlesRenderer = renderer.as_mut();
            let elements: DrmOutputRenderElements<_, SoraRenderElement> =
                DrmOutputRenderElements::new();
            // Tested by the kernel first; the old mode stays when it refuses.
            if let Err(err) = head.output.use_mode(mode, gles, &elements) {
                tracing::warn!(?err, ?wl_mode, "the display refused the mode");
                continue;
            }
            tracing::info!(name = %head.screen.name(), ?wl_mode, "display mode changed");
            head.screen
                .change_current_state(Some(wl_mode), None, None, None);
            state.on_output(&head.screen, Sora::fit_screen);
            changed = true;
        }
        if changed {
            state.arrange_screens();
        }
    }

    /// Refresh rates of a display at the size it has now, in mHz.
    pub fn refresh_rates(&self, screen: &Output) -> Vec<i32> {
        let device = self.output_manager.device();
        let Some(head) = self.heads.iter().find(|head| head.screen == *screen) else {
            return Vec::new();
        };
        let Ok(info) = device.get_connector(head.connector, false) else {
            return Vec::new();
        };
        let size = screen.current_mode().map(|mode| mode.size);
        let mut rates: Vec<i32> = info
            .modes()
            .iter()
            .filter(|mode| !mode.flags().contains(ModeFlags::INTERLACE))
            .map(|mode| OutputMode::from(*mode))
            .filter(|mode| Some(mode.size) == size)
            .map(|mode| mode.refresh)
            .collect();
        rates.sort_unstable();
        rates.dedup();
        rates
    }

    /// Registers the DRM notifier, session notifier and libinput source in
    /// the calloop loop.
    pub fn install_sources(
        &mut self,
        handle: &LoopHandle<'static, App>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(sources) = self.sources.take() else {
            return Ok(());
        };
        handle.insert_source(
            sources.device,
            |event, _metadata, app: &mut App| match event {
                DrmEvent::VBlank(crtc) => vblank(app, crtc),
                DrmEvent::Error(err) => tracing::warn!(error = ?err, "drm event error"),
            },
        )?;
        handle.insert_source(sources.session, |event, _, app: &mut App| {
            session_event(app, event);
        })?;
        handle.insert_source(sources.libinput, |event, _, app: &mut App| {
            input::handle_libinput_event(app, event);
        })?;
        // Without it everything works but plugging in a display.
        let watched = UdevBackend::new(self.session.seat())
            .map_err(|err| err.to_string())
            .and_then(|udev| {
                handle
                    .insert_source(udev, |event, _, app: &mut App| {
                        if let (UdevEvent::Changed { .. }, RenderBackend::Drm(drm)) =
                            (event, &mut app.backend)
                        {
                            drm.rescan = Some(Rescan::new(true));
                        }
                    })
                    .map_err(|err| err.to_string())
            });
        if let Err(err) = watched {
            tracing::warn!(err, "displays plugged in later are not noticed");
        }
        Ok(())
    }
}

fn vblank(app: &mut App, crtc: crtc::Handle) {
    let RenderBackend::Drm(drm) = &mut app.backend else {
        return;
    };
    let head = drm.heads.iter_mut().find(|head| head.crtc == crtc);
    if let Some(head) = head.filter(|head| head.frame_pending) {
        head.frame_pending = false;
        if let Err(err) = head.output.frame_submitted() {
            tracing::warn!(error = ?err, "drm frame_submitted failed");
        }
    }
}

fn session_event(app: &mut App, event: SessionEvent) {
    let RenderBackend::Drm(drm) = &mut app.backend else {
        return;
    };
    match event {
        SessionEvent::PauseSession => {
            tracing::info!("session paused");
            drm.libinput.suspend();
            drm.output_manager.pause();
            for head in &mut drm.heads {
                head.frame_pending = false;
            }
            drm.active = false;
        }
        SessionEvent::ActivateSession => {
            tracing::info!("session activated");
            if let Err(err) = drm.libinput.resume() {
                tracing::warn!(?err, "libinput resume failed");
            }
            if let Err(err) = drm.output_manager.activate(false) {
                tracing::warn!(?err, "drm output activate failed");
            }
            drm.active = true;
            // Displays may have come and gone meanwhile.
            drm.rescan = Some(Rescan::new(true));
            app.state.layout_dirty = true;
            app.state.full_damage = true;
        }
    }
}

/// Renders and queues a DRM frame for every screen with damage.
pub fn render_frames(state: &mut Sora, drm: &mut DrmBackend, start: Instant, render_debug: bool) {
    // No new frames while displays are looked for: with several of them there would
    // always be one on its way.
    if !drm.active || drm.rescan.is_some() {
        return;
    }
    let DrmBackend {
        gpus,
        render_node,
        heads,
        ..
    } = drm;
    for head in heads {
        if head.frame_pending || head.lost {
            continue;
        }
        let screen = head.screen.clone();
        let done = state.on_output(&screen, |state| {
            render_head(state, head, gpus, render_node, start, render_debug)
        });
        // Losing DRM master on a VT switch or a rejected commit is transient:
        // keep the session alive. Damage stays pending, so the next event or the
        // 1 Hz housekeeping timer retries.
        if let Some(Err(err)) = done {
            tracing::warn!(error = %err, name = %screen.name(), "drm frame failed, will retry");
        }
    }
}

fn render_head(
    state: &mut Sora,
    head: &mut Head,
    gpus: &mut GpuManager<GbmBackend>,
    render_node: &DrmNode,
    start: Instant,
    render_debug: bool,
) -> Result<(), String> {
    if state.screen_off() {
        if !head.dark {
            head.output
                .with_compositor(|compositor| compositor.clear())
                .map_err(|err| format!("display not turned off: {err:?}"))?;
            head.dark = true;
        }
        return Ok(());
    }
    head.dark = false;
    let Some(size) = state.output.current_mode().map(|mode| mode.size) else {
        return Ok(());
    };
    let scale = smithay::utils::Scale::from(render::output_scale(state));
    let mut renderer = gpus
        .single_renderer(render_node)
        .map_err(|err| format!("drm renderer: {err:?}"))?;
    let gles: &mut GlesRenderer = renderer.as_mut();
    let Some(mut prepared) = render::prepare_scene(state, gles, size, scale, render_debug, true)
    else {
        return Ok(());
    };
    crate::screencopy::capture_pending(state, gles, &prepared, size, scale);
    render::warm_scene(state, gles, &mut prepared, scale);
    let clear_color = render::clear_color(state);
    let elements = [render::SceneElement::new(prepared, scale)];
    let is_empty = head
        .output
        .render_frame(gles, &elements, clear_color, FrameFlags::DEFAULT)
        .map_err(|err| format!("drm render_frame failed: {err:?}"))?
        .is_empty;
    if !is_empty {
        head.output
            .queue_frame(())
            .map_err(|err| format!("drm queue_frame failed: {err:?}"))?;
        head.frame_pending = true;
    }
    drop(renderer);
    render::finish_frame(state, start);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pick_mode;

    const MODES: &[(i32, i32, i32, bool)] = &[
        (2880, 1800, 60_000, true),
        (2880, 1800, 120_001, false),
        (1920, 1080, 144_000, false),
        (1920, 1080, 59_940, false),
    ];

    #[test]
    fn fastest_mode_at_the_preferred_resolution_by_default() {
        assert_eq!(pick_mode(MODES, None, None), Some(1));
        // An unknown resolution falls back to the preferred one.
        assert_eq!(pick_mode(MODES, Some((640, 480)), None), Some(1));
        assert_eq!(pick_mode(&[], None, None), None);
    }

    #[test]
    fn configured_resolution_and_refresh_are_honoured() {
        assert_eq!(pick_mode(MODES, None, Some(60.0)), Some(0));
        assert_eq!(pick_mode(MODES, None, Some(120.0)), Some(1));
        assert_eq!(pick_mode(MODES, Some((1920, 1080)), None), Some(2));
        assert_eq!(pick_mode(MODES, Some((1920, 1080)), Some(60.0)), Some(3));
    }
}
