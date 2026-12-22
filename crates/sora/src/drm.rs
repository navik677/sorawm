//! Native DRM/KMS + libinput backend for a real login session.
//!
//! Single-GPU, single-output path using libseat/logind, GBM/EGL through
//! smithay's `GbmGlesBackend`, DrmOutputManager scanout and libinput for
//! keyboard/pointer input. Selected with `SORA_BACKEND=drm` or `--drm`.

use std::time::Instant;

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
        udev::primary_gpu,
    },
    output::{Mode as OutputMode, Output, PhysicalProperties, Scale as OutputScale, Subpixel},
    reexports::{
        drm::control::{Device as _, Mode as DrmMode, ModeFlags, ModeTypeFlags, connector, crtc},
        input::Libinput,
        rustix::fs::OFlags,
        wayland_server::DisplayHandle,
    },
    utils::{DeviceFd, Logical, Physical, Size},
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

/// Live DRM backend state kept in `App`.
pub struct DrmBackend {
    pub gpus: GpuManager<GbmBackend>,
    pub render_node: DrmNode,
    pub output_manager: DrmOutputManagerType,
    pub output: DrmOutputType,
    pub mode_size: Size<i32, Physical>,
    pub scale: f64,
    pub libinput: Libinput,
    /// Plugged in input devices, to configure them again.
    pub devices: Vec<smithay::reexports::input::Device>,
    connector: connector::Handle,
    /// The settings may want another mode.
    pub mode_dirty: bool,
    /// Kept for VT switching.
    pub session: LibSeatSession,
    pub sources: Option<DrmSources>,
    pub frame_pending: bool,
    pub active: bool,
    /// The display was turned off; the next frame turns it on.
    dark: bool,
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

fn find_connector(
    device: &DrmDevice,
    config: &Config,
) -> Result<(connector::Info, crtc::Handle, DrmMode), String> {
    let resources = device
        .resource_handles()
        .map_err(|err| format!("drm resource_handles: {err}"))?;
    for handle in resources.connectors() {
        let Ok(info) = device.get_connector(*handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected || info.modes().is_empty() {
            continue;
        }
        let mode = configured_mode(&info, config);
        let crtc = info
            .encoders()
            .iter()
            .find_map(|encoder| {
                device
                    .get_encoder(*encoder)
                    .ok()
                    .and_then(|encoder| encoder.crtc())
            })
            .or_else(|| resources.crtcs().first().copied());
        if let Some(crtc) = crtc {
            return Ok((info, crtc, mode));
        }
    }
    Err("no connected DRM connector with a usable CRTC".to_string())
}

/// Initializes libseat, the primary DRM device, GBM/EGL rendering and output.
pub fn init(config: &Config, dh: &DisplayHandle) -> Result<DrmInit, Box<dyn std::error::Error>> {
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

    let (connector_info, crtc, drm_mode) = find_connector(&drm_device, config)?;
    let output_name = connector_name(&connector_info);
    let wl_mode = OutputMode::from(drm_mode);
    let output = Output::new(
        output_name.clone(),
        PhysicalProperties {
            size: {
                let (w, h) = connector_info.size().unwrap_or((0, 0));
                (w as i32, h as i32).into()
            },
            subpixel: Subpixel::Unknown,
            make: "sora".to_string(),
            model: "drm".to_string(),
        },
    );
    let scale = config
        .monitor_for(&output_name)
        .and_then(|monitor| monitor.scale)
        .unwrap_or(1.0);
    output.change_current_state(
        Some(wl_mode),
        None,
        Some(OutputScale::Fractional(scale)),
        None,
    );
    output.set_preferred(wl_mode);
    let _global = output.create_global::<Sora>(dh);
    let (mode_w, mode_h) = drm_mode.size();
    let mode_size = Size::from((mode_w as i32, mode_h as i32));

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

    tracing::info!(output = %output_name, ?mode_size, refresh = wl_mode.refresh, scale, ?crtc, "DRM output ready");

    let output_size = Size::from((
        (mode_size.w as f64 / scale).round() as i32,
        (mode_size.h as f64 / scale).round() as i32,
    ));

    Ok(DrmInit {
        backend: DrmBackend {
            gpus,
            render_node,
            output_manager,
            output: drm_output,
            mode_size,
            scale,
            libinput: libinput_context,
            devices: Vec::new(),
            connector: connector_info.handle(),
            mode_dirty: false,
            sources: Some(DrmSources {
                device: device_notifier,
                session: session_notifier,
                libinput: libinput_backend,
            }),
            frame_pending: false,
            active: session.is_active(),
            dark: false,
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

    /// Changes the mode when the settings ask for another one. Waits for a frame
    /// that is on its way to the screen.
    pub fn follow_mode(&mut self, state: &mut Sora) {
        if !self.mode_dirty || self.frame_pending || !self.active {
            return;
        }
        self.mode_dirty = false;
        let device = self.output_manager.device();
        let info = match device.get_connector(self.connector, false) {
            Ok(info) if !info.modes().is_empty() => info,
            _ => return,
        };
        let mode = configured_mode(&info, &state.config);
        let wl_mode = OutputMode::from(mode);
        if state.output.current_mode() == Some(wl_mode) {
            return;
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
        if let Err(err) = self.output.use_mode(mode, gles, &elements) {
            tracing::warn!(?err, ?wl_mode, "the display refused the mode");
            return;
        }
        drop(renderer);
        tracing::info!(?wl_mode, "display mode changed");
        self.mode_size = wl_mode.size;
        state
            .output
            .change_current_state(Some(wl_mode), None, None, None);
        state.output_size = Size::from((
            (wl_mode.size.w as f64 / self.scale).round() as i32,
            (wl_mode.size.h as f64 / self.scale).round() as i32,
        ));
        if state.locked {
            state.resize_lock_surfaces();
        }
        state.layout_dirty = true;
        state.full_damage = true;
    }

    /// Refresh rates of the display at the size it has now, in mHz.
    pub fn refresh_rates(&self) -> Vec<i32> {
        let device = self.output_manager.device();
        let Ok(info) = device.get_connector(self.connector, false) else {
            return Vec::new();
        };
        let mut rates: Vec<i32> = info
            .modes()
            .iter()
            .filter(|mode| !mode.flags().contains(ModeFlags::INTERLACE))
            .map(|mode| OutputMode::from(*mode))
            .filter(|mode| mode.size == self.mode_size)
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
        Ok(())
    }
}

fn vblank(app: &mut App, _crtc: crtc::Handle) {
    let RenderBackend::Drm(drm) = &mut app.backend else {
        return;
    };
    if drm.frame_pending {
        drm.frame_pending = false;
        if let Err(err) = drm.output.frame_submitted() {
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
            drm.frame_pending = false;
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
            app.state.layout_dirty = true;
            app.state.full_damage = true;
        }
    }
}

/// Renders and queues one DRM frame when the scene has damage.
pub fn render_frame(
    state: &mut Sora,
    drm: &mut DrmBackend,
    start: Instant,
    render_debug: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    if !drm.active || drm.frame_pending {
        return Ok(false);
    }
    if state.screen_off() {
        if !drm.dark {
            drm.output
                .with_compositor(|compositor| compositor.clear())
                .map_err(|err| format!("display not turned off: {err:?}"))?;
            drm.dark = true;
        }
        return Ok(false);
    }
    drm.dark = false;
    let size = state
        .output
        .current_mode()
        .map(|mode| mode.size)
        .unwrap_or(drm.mode_size);
    let scale = smithay::utils::Scale::from(state.output.current_scale().fractional_scale());
    let DrmBackend {
        gpus,
        render_node,
        output,
        frame_pending,
        ..
    } = drm;
    let mut renderer = gpus
        .single_renderer(render_node)
        .map_err(|err| format!("drm renderer: {err:?}"))?;
    let gles: &mut GlesRenderer = renderer.as_mut();
    let Some(mut prepared) = render::prepare_scene(state, gles, size, scale, render_debug, true)
    else {
        return Ok(false);
    };
    crate::screencopy::capture_pending(state, gles, &prepared, size, scale);
    render::warm_scene(state, gles, &mut prepared, scale);
    let clear_color = render::clear_color(state);
    let element = render::SceneElement::new(prepared, scale);
    let elements = [element];
    let is_empty = output
        .render_frame(gles, &elements, clear_color, FrameFlags::DEFAULT)
        .map_err(|err| format!("drm render_frame failed: {err:?}"))?
        .is_empty;
    if !is_empty {
        output
            .queue_frame(())
            .map_err(|err| format!("drm queue_frame failed: {err:?}"))?;
        *frame_pending = true;
    }
    drop(renderer);
    render::finish_frame(state, start);
    Ok(true)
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
