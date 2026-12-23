//! wlr-screencopy-v1 (shm capture) support for screenshots, recording and
//! portal-based screen sharing.
//!
//! Capture requests are queued on the compositor state and serviced on the
//! next rendered frame: the scene is drawn into a GLES offscreen renderbuffer,
//! read back and copied into the client's wl_shm buffer.

use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use smithay::{
    backend::renderer::{
        Bind, ExportMem, Frame, Offscreen, Renderer,
        gles::{GlesRenderbuffer, GlesRenderer},
    },
    output::Output,
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            backend::{ClientId, GlobalId},
            protocol::{wl_buffer, wl_shm},
        },
    },
    utils::{Buffer as BufferCoords, Physical, Rectangle, Size, Transform},
    wayland::shm::with_buffer_contents_mut,
};

use crate::{
    render::{PreparedScene, draw_plain, draw_prepared},
    state::Sora,
};

const MANAGER_VERSION: u32 = 3;

/// Pending capture request bound to a client `zwlr_screencopy_frame_v1`.
pub struct PendingFrame {
    pub frame: ZwlrScreencopyFrameV1,
    pub buffer: wl_buffer::WlBuffer,
    pub output: Output,
    /// Region of the output to copy, in physical output pixels.
    pub crop: Rectangle<i32, Physical>,
    pub with_damage: bool,
}

/// User data attached to each screencopy frame resource.
pub struct FrameUserData {
    /// None: there is no such screen.
    pub output: Option<Output>,
    pub crop: Rectangle<i32, Physical>,
    pub used: Mutex<bool>,
}

/// State of the `zwlr_screencopy_manager_v1` global.
pub struct ScreencopyState {
    pending: Vec<PendingFrame>,
}

impl ScreencopyState {
    pub fn new(dh: &DisplayHandle) -> Self {
        let _global: GlobalId =
            dh.create_global::<Sora, ZwlrScreencopyManagerV1, _>(MANAGER_VERSION, ());
        Self {
            pending: Vec::new(),
        }
    }

    /// The screen is gone.
    pub fn fail(&mut self, output: &Output) {
        for item in (self.pending).extract_if(.., |item| item.output == *output) {
            item.frame.failed();
        }
    }

    fn push(&mut self, frame: PendingFrame) {
        self.pending.push(frame);
    }
}

fn output_info(state: &Sora) -> (Size<i32, Physical>, Size<i32, smithay::utils::Logical>) {
    let scale = state.output.current_scale().fractional_scale();
    let logical = state.output_size;
    let physical = state
        .output
        .current_mode()
        .map(|mode| mode.size)
        .unwrap_or_else(|| {
            Size::from((
                (logical.w as f64 * scale).round() as i32,
                (logical.h as f64 * scale).round() as i32,
            ))
        });
    (physical, logical)
}

fn full_crop(state: &Sora) -> Rectangle<i32, Physical> {
    let (physical, _) = output_info(state);
    Rectangle::from_size(physical)
}

fn region_crop(
    state: &Sora,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Option<Rectangle<i32, Physical>> {
    let (physical, logical) = output_info(state);
    if logical.w <= 0 || logical.h <= 0 || physical.w <= 0 || physical.h <= 0 {
        return None;
    }
    let x0 = x.clamp(0, logical.w);
    let y0 = y.clamp(0, logical.h);
    let x1 = x.saturating_add(width).clamp(0, logical.w);
    let y1 = y.saturating_add(height).clamp(0, logical.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let sx = physical.w as f64 / logical.w as f64;
    let sy = physical.h as f64 / logical.h as f64;
    let px = (x0 as f64 * sx).round() as i32;
    let py = (y0 as f64 * sy).round() as i32;
    let pw = (((x1 - x0) as f64 * sx).round() as i32).max(1);
    let ph = (((y1 - y0) as f64 * sy).round() as i32).max(1);
    let crop = Rectangle::new((px, py).into(), (pw, ph).into());
    crop.intersection(Rectangle::from_size(physical))
        .filter(|crop| crop.size.w > 0 && crop.size.h > 0)
}

fn send_buffer_event(frame: &ZwlrScreencopyFrameV1, crop: Rectangle<i32, Physical>) {
    frame.buffer(
        wl_shm::Format::Argb8888,
        crop.size.w.max(0) as u32,
        crop.size.h.max(0) as u32,
        (crop.size.w.max(0) * 4) as u32,
    );
    // Version 3 clients wait for the end of the buffer type list; shm is the
    // only entry.
    if frame.version() >= zwlr_screencopy_frame_v1::EVT_BUFFER_DONE_SINCE {
        frame.buffer_done();
    }
}

/// Without a crop there is nothing to copy.
fn init_frame(
    data_init: &mut DataInit<'_, Sora>,
    frame: New<ZwlrScreencopyFrameV1>,
    output: Option<Output>,
    crop: Option<Rectangle<i32, Physical>>,
) {
    let data = FrameUserData {
        output,
        crop: crop.unwrap_or_default(),
        used: Mutex::new(false),
    };
    let frame = data_init.init(frame, data);
    match crop {
        Some(crop) => send_buffer_event(&frame, crop),
        None => frame.failed(),
    }
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, (), Sora> for ScreencopyState {
    fn bind(
        _state: &mut Sora,
        _dh: &DisplayHandle,
        _client: &Client,
        resource: New<ZwlrScreencopyManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Sora>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, (), Sora> for ScreencopyState {
    fn request(
        state: &mut Sora,
        _client: &Client,
        _manager: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _data: &(),
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, Sora>,
    ) {
        match request {
            zwlr_screencopy_manager_v1::Request::CaptureOutput {
                frame,
                overlay_cursor: _,
                output,
            } => {
                let output = Output::from_resource(&output);
                let crop =
                    (output.as_ref()).and_then(|output| state.on_output(output, |s| full_crop(s)));
                init_frame(data_init, frame, output, crop);
            }
            zwlr_screencopy_manager_v1::Request::CaptureOutputRegion {
                frame,
                overlay_cursor: _,
                output,
                x,
                y,
                width,
                height,
            } => {
                let output = Output::from_resource(&output);
                let crop = (output.as_ref())
                    .and_then(|output| {
                        state.on_output(output, |s| region_crop(s, x, y, width, height))
                    })
                    .flatten();
                init_frame(data_init, frame, output, crop);
            }
            zwlr_screencopy_manager_v1::Request::Destroy => {}
            _ => {}
        }
    }
}

fn queue_copy(
    state: &mut Sora,
    frame: &ZwlrScreencopyFrameV1,
    data: &FrameUserData,
    buffer: wl_buffer::WlBuffer,
    with_damage: bool,
) {
    let mut used = data.used.lock().unwrap_or_else(|err| err.into_inner());
    if *used {
        frame.post_error(
            zwlr_screencopy_frame_v1::Error::AlreadyUsed,
            "frame already used for copy",
        );
        return;
    }
    *used = true;
    let output = data.output.clone();
    // Make sure the next tick renders a frame even if nothing else damaged.
    let found = output.filter(|_| data.crop.size.w > 0 && data.crop.size.h > 0);
    let Some(output) = found.filter(|output| {
        state
            .on_output(output, |state| state.full_damage = true)
            .is_some()
    }) else {
        frame.failed();
        return;
    };
    state.screencopy.push(PendingFrame {
        frame: frame.clone(),
        output,
        buffer,
        crop: data.crop,
        with_damage,
    });
}

impl Dispatch<ZwlrScreencopyFrameV1, FrameUserData, Sora> for ScreencopyState {
    fn request(
        state: &mut Sora,
        _client: &Client,
        frame: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        data: &FrameUserData,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, Sora>,
    ) {
        match request {
            zwlr_screencopy_frame_v1::Request::Copy { buffer } => {
                queue_copy(state, frame, data, buffer, false);
            }
            zwlr_screencopy_frame_v1::Request::CopyWithDamage { buffer } => {
                queue_copy(state, frame, data, buffer, true);
            }
            zwlr_screencopy_frame_v1::Request::Destroy => {
                let id = frame.id();
                state
                    .screencopy
                    .pending
                    .retain(|pending| pending.frame.id() != id);
            }
            _ => {}
        }
    }

    fn destroyed(
        state: &mut Sora,
        _client: ClientId,
        frame: &ZwlrScreencopyFrameV1,
        _data: &FrameUserData,
    ) {
        let id = frame.id();
        state
            .screencopy
            .pending
            .retain(|pending| pending.frame.id() != id);
    }
}

/// Renders the prepared scene offscreen and satisfies all queued screencopy
/// frames (including blur, rounded corners and borders).
pub fn capture_pending(
    state: &mut Sora,
    renderer: &mut GlesRenderer,
    prepared: &PreparedScene,
    size: Size<i32, Physical>,
    scale: smithay::utils::Scale<f64>,
) {
    let output = &state.output;
    let pending: Vec<_> = (state.screencopy.pending)
        .extract_if(.., |frame| frame.output == *output)
        .collect();
    if pending.is_empty() {
        return;
    }
    match capture_pixels(renderer, prepared, size, scale) {
        Ok((pixels, width, height)) => {
            for item in pending {
                let result = write_frame(&item, &pixels, width, height);
                if let Err(err) = result {
                    tracing::debug!(?err, "screencopy copy failed");
                    item.frame.failed();
                }
            }
        }
        Err(err) => {
            tracing::warn!(?err, "screencopy render failed");
            for item in pending {
                item.frame.failed();
            }
        }
    }
}

fn capture_pixels(
    renderer: &mut GlesRenderer,
    prepared: &PreparedScene,
    size: Size<i32, Physical>,
    scale: smithay::utils::Scale<f64>,
) -> Result<(Vec<u8>, i32, i32), String> {
    let buffer_size = Size::<i32, BufferCoords>::from((size.w, size.h));
    let mut target = Offscreen::<GlesRenderbuffer>::create_buffer(
        renderer,
        smithay::backend::allocator::Fourcc::Argb8888,
        buffer_size,
    )
    .map_err(|err| format!("offscreen create: {err:?}"))?;
    let mut framebuffer = renderer
        .bind(&mut target)
        .map_err(|err| format!("offscreen bind: {err:?}"))?;
    let mut frame = renderer
        .render(&mut framebuffer, size, Transform::Flipped180)
        .map_err(|err| format!("offscreen render: {err:?}"))?;
    if let Err(err) = draw_prepared(&mut frame, prepared, scale) {
        tracing::warn!(?err, "screencopy effect draw failed, using plain fallback");
        draw_plain(&mut frame, &prepared.scene, size, scale)
            .map_err(|err| format!("offscreen draw: {err:?}"))?;
    }
    frame
        .finish()
        .map_err(|err| format!("offscreen finish: {err:?}"))?
        .wait()
        .map_err(|err| format!("offscreen sync: {err:?}"))?;
    let mapping = renderer
        .copy_framebuffer(
            &framebuffer,
            Rectangle::from_size(buffer_size),
            smithay::backend::allocator::Fourcc::Argb8888,
        )
        .map_err(|err| format!("offscreen copy: {err:?}"))?;
    let bytes = renderer
        .map_texture(&mapping)
        .map_err(|err| format!("offscreen map: {err:?}"))?
        .to_vec();
    let (width, height) = (size.w, size.h);
    Ok((bytes, width, height))
}

fn write_frame(
    item: &PendingFrame,
    pixels: &[u8],
    full_width: i32,
    full_height: i32,
) -> Result<(), String> {
    let crop = item.crop;
    if crop.loc.x < 0
        || crop.loc.y < 0
        || crop.loc.x + crop.size.w > full_width
        || crop.loc.y + crop.size.h > full_height
    {
        return Err("crop out of bounds".into());
    }
    let written = with_buffer_contents_mut(&item.buffer, |ptr, len, data| -> Result<(), String> {
        if data.format != wl_shm::Format::Argb8888 && data.format != wl_shm::Format::Xrgb8888 {
            return Err(format!("unsupported shm format {:?}", data.format));
        }
        if data.width != crop.size.w || data.height != crop.size.h {
            return Err(format!(
                "buffer size {}x{} does not match frame {}x{}",
                data.width, data.height, crop.size.w, crop.size.h
            ));
        }
        if data.stride < data.width * 4 || data.offset < 0 {
            return Err("invalid stride/offset".into());
        }
        let row_bytes = (crop.size.w * 4) as usize;
        let src_stride = (full_width * 4) as usize;
        let dst_stride = data.stride as usize;
        let total_needed =
            data.offset as usize + dst_stride * (crop.size.h as usize - 1) + row_bytes;
        if total_needed > len {
            return Err("buffer too small".into());
        }
        let src_len = src_stride * full_height as usize;
        if src_len > pixels.len() {
            return Err("captured pixels too small".into());
        }
        // glReadPixels from the offscreen framebuffer is bottom-up; flip rows
        // so the shm buffer is top-down.
        for y in 0..crop.size.h {
            let src_y = full_height - 1 - (crop.loc.y + y);
            let src_off = src_y as usize * src_stride + (crop.loc.x * 4) as usize;
            let dst_off = data.offset as usize + y as usize * dst_stride;
            // SAFETY: bounds checked above; shm pool memory is writable.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    pixels.as_ptr().add(src_off),
                    ptr.add(dst_off),
                    row_bytes,
                );
            }
        }
        Ok(())
    });
    match written {
        Ok(Ok(())) => {
            if item.with_damage {
                item.frame
                    .damage(0, 0, crop.size.w as u32, crop.size.h as u32);
            }
            item.frame.flags(zwlr_screencopy_frame_v1::Flags::empty());
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let secs = now.as_secs();
            item.frame
                .ready((secs >> 32) as u32, secs as u32, now.subsec_nanos());
            Ok(())
        }
        Ok(Err(err)) => Err(err),
        Err(err) => Err(format!("shm buffer access: {err:?}")),
    }
}
