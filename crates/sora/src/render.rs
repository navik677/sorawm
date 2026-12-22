//! Frame rendering: backend-agnostic scene building plus the winit frame path.

use std::{collections::HashMap, time::Instant};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Color32F, Frame, ImportAll, ImportMem, Renderer,
            element::{
                AsRenderElements, Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
            utils::draw_render_elements,
        },
        winit::WinitGraphicsBackend,
    },
    desktop::layer_map_for_output,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::Resource as _,
    render_elements,
    utils::{Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer as WlrLayer},
};

use crate::{
    config::Rgba,
    state::{Sora, send_frames},
};

/// Offset of the floating-window drop shadow, in physical pixels.
const SHADOW_OFFSET: i32 = 6;

render_elements! {
    /// All render elements produced by sora: wayland surfaces, solid color
    /// bars (shadows/borders) and the memory-backed cursor.
    pub SoraRenderElement<R> where R: ImportAll + ImportMem;
    Surface = WaylandSurfaceRenderElement<R>,
    Solid = SolidColorRenderElement,
    Memory = MemoryRenderBufferRenderElement<R>,
}

/// Loads a named XCursor icon from the active theme (with a simple fallback).
fn load_cursor_icon(
    icon: smithay::input::pointer::CursorIcon,
) -> Option<(MemoryRenderBuffer, i32, i32)> {
    let theme_name = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "Adwaita".to_string());
    let theme = xcursor::CursorTheme::load(&theme_name);
    let path = std::iter::once(icon.name())
        .chain(icon.alt_names().iter().copied())
        .find_map(|name| theme.load_icon(name));
    if let Some(path) = path
        && let Ok(bytes) = std::fs::read(path)
        && let Some(images) = xcursor::parser::parse_xcursor(&bytes)
        && let Some(image) = images.iter().min_by_key(|image| {
            let target = std::env::var("XCURSOR_SIZE")
                .ok()
                .and_then(|value| value.parse::<i32>().ok())
                .unwrap_or(24);
            (image.size as i32 - target).abs()
        })
    {
        let buffer = MemoryRenderBuffer::from_slice(
            &image.pixels_rgba,
            Fourcc::Argb8888,
            (image.width as i32, image.height as i32),
            1,
            Transform::Normal,
            None,
        );
        return Some((buffer, image.xhot as i32, image.yhot as i32));
    }
    // Minimal visible fallback if no cursor theme is installed.
    let buffer = MemoryRenderBuffer::from_slice(
        &[0xff, 0xff, 0xff, 0xff].repeat(64),
        Fourcc::Argb8888,
        (8, 8),
        1,
        Transform::Normal,
        None,
    );
    Some((buffer, 0, 0))
}

fn color(rgba: Rgba) -> Color32F {
    Color32F::new(rgba.r, rgba.g, rgba.b, rgba.a)
}

/// A fully built frame: elements are in front-to-back order as expected by
/// both `draw_render_elements` and `DrmOutput::render_frame`.
pub struct Scene<R: Renderer> {
    pub elements: Vec<SoraRenderElement<R>>,
    pub clear_color: Color32F,
}

/// Builds the screen contents for the current active workspace (plus the
/// outgoing workspace while the switch animation runs). Returns `None` when
/// nothing is damaged and no frame is needed.
pub fn build_scene<R>(
    state: &mut Sora,
    renderer: &mut R,
    size: Size<i32, Physical>,
    scale: Scale<f64>,
    render_debug: bool,
    draw_cursor: bool,
) -> Option<Scene<R>>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Clone + Send + 'static,
{
    let output = state.output.clone();
    let clear_color = color(state.config.decoration.background);
    let border_active = color(state.config.decoration.border_active);
    let border_inactive = color(state.config.decoration.border_inactive);
    let border_width = state.config.decoration.border_width;

    let active = state.active_workspace;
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
        let window_size = entry
            .window
            .geometry()
            .size
            .to_physical_precise_round(scale);
        let rect = Rectangle::new(loc, window_size);
        damage = Some(match damage {
            Some(acc) => acc.merge(rect),
            None => rect,
        });
    }
    damage?;

    fn cached_solid<R: ImportAll + ImportMem>(
        cache: &mut HashMap<(crate::layout::WindowId, u8), SolidColorBuffer>,
        key: (crate::layout::WindowId, u8),
        rect: Rectangle<i32, Physical>,
        color: Color32F,
        scale: Scale<f64>,
    ) -> SoraRenderElement<R> {
        let logical = Size::from((
            (rect.size.w as f64 / scale.x).round().max(1.0) as i32,
            (rect.size.h as f64 / scale.x).round().max(1.0) as i32,
        ));
        let buffer = cache
            .entry(key)
            .or_insert_with(|| SolidColorBuffer::new(logical, color));
        buffer.update(logical, color);
        SoraRenderElement::Solid(SolidColorRenderElement::from_buffer(
            buffer,
            rect.loc,
            scale,
            1.0,
            Kind::Unspecified,
        ))
    }

    let mut solid_cache = std::mem::take(&mut state.solid_cache);
    let focused = state.focused;
    // Both consumers (`draw_render_elements` and `DrmOutput::render_frame`)
    // expect elements in front-to-back order (topmost first).
    let mut elements: Vec<SoraRenderElement<R>> = Vec::new();

    // Software cursor on top of everything (DRM native backend; winit has
    // the host compositor cursor).
    if draw_cursor {
        let status = state.cursor_status.clone();
        match status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(surface) => {
                if !surface.is_alive() {
                    state.cursor_status = CursorImageStatus::default_named();
                } else {
                    let hotspot = with_states(&surface, |states| {
                        states
                            .data_map
                            .get::<CursorImageSurfaceData>()
                            .and_then(|data| data.lock().ok().map(|data| data.hotspot))
                    })
                    .unwrap_or_default();
                    let loc = Point::from((
                        state.pointer_pos.x - hotspot.x as f64,
                        state.pointer_pos.y - hotspot.y as f64,
                    ))
                    .to_physical_precise_round(scale);
                    let cursor_elements: Vec<SoraRenderElement<R>> =
                        render_elements_from_surface_tree(
                            renderer,
                            &surface,
                            loc,
                            scale,
                            1.0,
                            Kind::Cursor,
                        );
                    elements.extend(cursor_elements);
                }
            }
            CursorImageStatus::Named(icon) => {
                let name = icon.name().to_string();
                if !state.cursor_cache.contains_key(&name)
                    && let Some(loaded) = load_cursor_icon(icon)
                {
                    state.cursor_cache.insert(name.clone(), loaded);
                }
                if let Some((buffer, xhot, yhot)) = state.cursor_cache.get(&name) {
                    let loc = Point::from((
                        state.pointer_pos.x - *xhot as f64,
                        state.pointer_pos.y - *yhot as f64,
                    ))
                    .to_physical_precise_round(scale);
                    if let Ok(element) = MemoryRenderBufferRenderElement::<R>::from_buffer(
                        renderer,
                        loc,
                        buffer,
                        Some(1.0),
                        None,
                        None,
                        Kind::Cursor,
                    ) {
                        elements.push(SoraRenderElement::Memory(element));
                    }
                }
            }
        }
    }

    // Session lock covers everything except the cursor.
    if state.locked {
        for lock_surface in state.lock_surfaces.iter().rev() {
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
                Ok(Some(el)) => elements.push(SoraRenderElement::Surface(el)),
                Ok(None) => {}
                Err(err) => tracing::warn!(error = ?err, "lock surface render failed"),
            }
        }
    }

    // Layer surfaces, collected with their stacking order. Within a single
    // layer surface smithay already returns elements front-to-back.
    let mut layer_below: Vec<(u8, usize, Vec<SoraRenderElement<R>>)> = Vec::new();
    let mut layer_above: Vec<(u8, usize, Vec<SoraRenderElement<R>>)> = Vec::new();
    {
        let map = layer_map_for_output(&output);
        for (index, layer) in map.layers().enumerate() {
            let Some(geom) = map.layer_geometry(layer) else {
                continue;
            };
            if geom.size.w <= 0 || geom.size.h <= 0 {
                continue;
            }
            let loc = geom.loc.to_physical_precise_round(scale);
            let layer_elements: Vec<SoraRenderElement<R>> =
                AsRenderElements::render_elements(layer, renderer, loc, scale, 1.0);
            let order = match layer.layer() {
                WlrLayer::Background => 0,
                WlrLayer::Bottom => 1,
                WlrLayer::Top => 2,
                WlrLayer::Overlay => 3,
            };
            if order <= 1 {
                layer_below.push((order, index, layer_elements));
            } else {
                layer_above.push((order, index, layer_elements));
            }
        }
    }

    // Top/Overlay layer surfaces (bars, launchers) in front of windows.
    layer_above
        .sort_by_key(|(order, index, _)| (std::cmp::Reverse(*order), std::cmp::Reverse(*index)));
    for (_, _, layer_elements) in layer_above {
        elements.extend(layer_elements);
    }

    // Windows from front to back. `AsRenderElements` for a window returns
    // its whole surface tree (subsurfaces, popups, toplevel) already
    // front-to-back; keep that order intact. Borders go above the content,
    // shadows below it.
    let mut prepared: Vec<(crate::layout::WindowId, Vec<SoraRenderElement<R>>)> = Vec::new();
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
            tracing::debug!(geometry = ?entry.window.geometry(), ?info, "render window state");
        }
        let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
            .to_physical_precise_round(scale);
        let surface_elements: Vec<SoraRenderElement<R>> = AsRenderElements::render_elements(
            &entry.window,
            renderer,
            loc,
            scale,
            (entry.alpha.value * entry.opacity as f64) as f32,
        );
        prepared.push((entry.id, surface_elements));
    }
    for (id, surface_elements) in prepared.into_iter().rev() {
        let Some(entry) = state.windows.iter().find(|entry| entry.id == id) else {
            continue;
        };
        let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
            .to_physical_precise_round(scale);
        let win_size = entry
            .window
            .geometry()
            .size
            .to_physical_precise_round(scale);
        let outer = Rectangle::new(loc, win_size);
        let visible = outer.size.w > 0 && outer.size.h > 0;

        if visible && border_width > 0 {
            let bw = (scale.x * border_width as f64).round().max(0.0) as i32;
            if bw > 0 {
                let border_color = if focused == Some(id) {
                    border_active
                } else {
                    border_inactive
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
                for (slot, bar) in bars.into_iter().enumerate() {
                    elements.push(cached_solid(
                        &mut solid_cache,
                        (id, 2 + slot as u8),
                        bar,
                        border_color,
                        scale,
                    ));
                }
            }
        }
        elements.extend(surface_elements);
        if visible && entry.floating {
            for (slot, (off, alpha)) in [(SHADOW_OFFSET * 2, 0.15), (SHADOW_OFFSET, 0.3)]
                .into_iter()
                .enumerate()
                .rev()
            {
                let rect = Rectangle::new(
                    Point::<i32, Physical>::from((loc.x + off, loc.y + off)),
                    win_size,
                );
                elements.push(cached_solid(
                    &mut solid_cache,
                    (id, slot as u8),
                    rect,
                    Color32F::new(0.0, 0.0, 0.0, alpha * entry.opacity),
                    scale,
                ));
            }
        }
    }

    // Layer surfaces below windows (Background/Bottom), frontmost first.
    layer_below
        .sort_by_key(|(order, index, _)| (std::cmp::Reverse(*order), std::cmp::Reverse(*index)));
    for (_, _, layer_elements) in layer_below {
        elements.extend(layer_elements);
    }

    state.solid_cache = solid_cache;
    Some(Scene {
        elements,
        clear_color,
    })
}

/// Sends frame callbacks and clears per-window dirty flags after a frame was
/// presented.
pub fn finish_frame(state: &mut Sora, start: Instant) {
    let active = state.active_workspace;
    let anim_prev = state.ws_anim.as_ref().map(|a| a.prev);
    let in_scene = |ws: usize| ws == active || anim_prev == Some(ws);
    let time = start.elapsed().as_millis() as u32;
    for entry in state
        .windows
        .iter_mut()
        .filter(|e| in_scene(e.workspace) && !e.minimized && !e.utility)
    {
        if let Some(surface) = entry.window.wl_surface() {
            send_frames(&surface, time);
        }
        entry.dirty = false;
    }
    let output = state.output.clone();
    for layer in layer_map_for_output(&output).layers() {
        send_frames(layer.layer_surface().wl_surface(), time);
    }
    for lock in &state.lock_surfaces {
        send_frames(lock.wl_surface(), time);
    }
    state.full_damage = false;
}

/// Winit frame path: clear, draw the scene and submit.
pub fn render_frame(
    state: &mut Sora,
    backend: &mut WinitGraphicsBackend<GlesRenderer>,
    start: Instant,
    render_debug: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let scale = Scale::from(output_scale(state));
    let size = backend.window_size();
    {
        let (renderer, mut framebuffer) = backend.bind()?;
        let Some(scene) = build_scene(state, renderer, size, scale, render_debug, false) else {
            return Ok(false);
        };
        crate::screencopy::capture_pending(state, renderer, &scene, size, scale);
        let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
        let full = Rectangle::from_size(size);
        frame.clear(scene.clear_color, &[full])?;
        draw_render_elements(&mut frame, scale.to_f64(), &scene.elements, &[full])?;
        let _ = frame.finish()?;
    }
    finish_frame(state, start);
    backend.submit(Some(&[Rectangle::from_size(size)]))?;
    Ok(true)
}

/// Effective output scale from the current wl_output state.
pub fn output_scale(state: &Sora) -> f64 {
    state.output.current_scale().fractional_scale()
}

/// Refresh rate in millihertz from the monitor rule (default 60 Hz).
pub fn output_refresh_mhz(state: &Sora) -> i32 {
    state
        .config
        .monitor_for(&state.output.name())
        .and_then(|monitor| monitor.refresh)
        .map(|hz| (hz * 1000.0).round() as i32)
        .unwrap_or(60_000)
}
