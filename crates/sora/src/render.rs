//! Frame rendering: windows (with borders/shadows), layer surfaces,
//! session lock and frame callbacks.

use std::time::Instant;

use smithay::{
    backend::{
        renderer::{
            Color32F, Frame, Renderer,
            element::{AsRenderElements, Kind, surface::WaylandSurfaceRenderElement},
            gles::GlesRenderer,
            utils::draw_render_elements,
        },
        winit::WinitGraphicsBackend,
    },
    desktop::layer_map_for_output,
    utils::{Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer as WlrLayer},
};

use crate::{
    config::Rgba,
    state::{Sora, send_frames},
};

/// Offset of the floating-window drop shadow, in physical pixels.
const SHADOW_OFFSET: i32 = 6;

fn color(rgba: Rgba) -> Color32F {
    Color32F::new(rgba.r, rgba.g, rgba.b, rgba.a)
}

/// Renders and submits a frame when damage is present. Returns whether a
/// frame was drawn.
pub fn render_frame(
    state: &mut Sora,
    backend: &mut WinitGraphicsBackend<GlesRenderer>,
    start: Instant,
    render_debug: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let scale = Scale::from(output_scale(state, backend));
    let size = backend.window_size();
    let output = state.output.clone();
    let clear_color = color(state.config.decoration.background);
    let border_active = color(state.config.decoration.border_active);
    let border_inactive = color(state.config.decoration.border_inactive);
    let border_width = state.config.decoration.border_width;

    // Only the active workspace (plus the outgoing carousel workspace while
    // animating) renders.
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
        return Ok(false);
    };

    {
        let (renderer, mut framebuffer) = backend.bind()?;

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
                tracing::debug!(geometry = ?entry.window.geometry(), ?info, "render window state");
            }
            let loc = Point::from((entry.loc.x + slide_x(entry.workspace), entry.loc.y))
                .to_physical_precise_round(scale);
            let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                AsRenderElements::render_elements(
                    &entry.window,
                    renderer,
                    loc,
                    scale,
                    (entry.alpha.value * entry.opacity as f64) as f32,
                );
            prepared.push((entry.id, elements));
        }

        let mut layer_below: Vec<(u8, Vec<WaylandSurfaceRenderElement<GlesRenderer>>)> = Vec::new();
        let mut layer_above: Vec<(u8, Vec<WaylandSurfaceRenderElement<GlesRenderer>>)> = Vec::new();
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
        }

        let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
        frame.clear(clear_color, &[Rectangle::from_size(size)])?;
        let full = Rectangle::from_size(size);
        let bw = (scale.x * border_width as f64).round().max(0.0) as i32;

        layer_below.sort_by_key(|(order, _)| *order);
        for (_, elements) in layer_below {
            draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;
        }

        for (id, elements) in prepared {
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

            if visible && entry.floating {
                for (off, alpha) in [(SHADOW_OFFSET * 2, 0.15), (SHADOW_OFFSET, 0.3)] {
                    let rect = Rectangle::new(
                        Point::<i32, Physical>::from((loc.x + off, loc.y + off)),
                        win_size,
                    );
                    frame.draw_solid(
                        rect,
                        &[full],
                        Color32F::new(0.0, 0.0, 0.0, alpha * entry.opacity),
                    )?;
                }
            }

            draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;

            if !visible || bw <= 0 {
                continue;
            }
            let color = if state.focused_window() == Some(id) {
                border_active
            } else {
                border_inactive
            };
            let bars = [
                Rectangle::new(outer.loc, Size::from((outer.size.w, bw))),
                Rectangle::new(
                    Point::<i32, Physical>::from((outer.loc.x, outer.loc.y + outer.size.h - bw)),
                    Size::from((outer.size.w, bw)),
                ),
                Rectangle::new(outer.loc, Size::from((bw, outer.size.h))),
                Rectangle::new(
                    Point::<i32, Physical>::from((outer.loc.x + outer.size.w - bw, outer.loc.y)),
                    Size::from((bw, outer.size.h)),
                ),
            ];
            for bar in bars {
                frame.draw_solid(bar, &[full], color)?;
            }
        }

        layer_above.sort_by_key(|(order, _)| *order);
        for (_, elements) in layer_above {
            draw_render_elements(&mut frame, scale.to_f64(), &elements, &[full])?;
        }

        if state.locked && !lock_elements.is_empty() {
            draw_render_elements(&mut frame, scale.to_f64(), &lock_elements, &[full])?;
        }
        tracing::debug!(?damage, "rendering frame");

        let _ = frame.finish()?;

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
        for layer in layer_map_for_output(&output).layers() {
            send_frames(layer.layer_surface().wl_surface(), time);
        }
        for lock in &state.lock_surfaces {
            send_frames(lock.wl_surface(), time);
        }
        state.full_damage = false;
    }

    // The frame is cleared and redrawn in full, so submit full damage.
    backend.submit(Some(&[Rectangle::from_size(size)]))?;
    Ok(true)
}

/// Effective output scale: monitor config overrides the host scale factor.
pub fn output_scale(state: &Sora, backend: &WinitGraphicsBackend<GlesRenderer>) -> f64 {
    state
        .config
        .monitor_for(&state.output.name())
        .and_then(|monitor| monitor.scale)
        .unwrap_or_else(|| backend.scale_factor())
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
