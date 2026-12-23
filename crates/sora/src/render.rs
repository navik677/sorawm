//! Frame rendering: scene building, custom GLES effects (rounded corners,
//! borders, shadows, Dual Kawase blur) and the winit frame path.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Blit, Color32F, Frame, Offscreen, Renderer, Texture, TextureFilter,
            element::{
                AsRenderElements, Element, Id, Kind, RenderElement,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::SolidColorRenderElement,
                surface::{
                    WaylandSurfaceRenderElement, WaylandSurfaceTexture,
                    render_elements_from_surface_tree,
                },
            },
            gles::{
                GlesError, GlesFrame, GlesPixelProgram, GlesRenderbuffer, GlesRenderer,
                GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType, UniformValue,
            },
            utils::CommitCounter,
        },
        winit::WinitGraphicsBackend,
    },
    desktop::layer_map_for_output,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::Resource as _,
    render_elements,
    utils::{Buffer as BufferCoords, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::wlr_layer::Layer as WlrLayer},
};

use crate::{
    config::{AppearanceConfig, Rgba},
    effects::{Affine, Pose, center, in_front, workspace_pose},
    state::{Sora, send_frames},
};

render_elements! {
    /// All render elements produced by sora: wayland surfaces, solid color
    /// bars (shadows/borders) and the memory-backed cursor.
    pub SoraRenderElement<=GlesRenderer>;
    Surface = WaylandSurfaceRenderElement<GlesRenderer>,
    Solid = SolidColorRenderElement,
    Memory = MemoryRenderBufferRenderElement<GlesRenderer>,
    Snapshot = SnapshotElement,
}

/// A surface texture that outlives its surface.
#[derive(Clone)]
pub struct SnapshotElement {
    id: Id,
    texture: GlesTexture,
    src: Rectangle<f64, BufferCoords>,
    geometry: Rectangle<i32, Physical>,
    transform: Transform,
    alpha: f32,
}

impl SnapshotElement {
    fn new(element: &SoraRenderElement, scale: Scale<f64>) -> Option<Self> {
        let SoraRenderElement::Surface(surface) = element else {
            return None;
        };
        let WaylandSurfaceTexture::Texture(texture) = surface.texture() else {
            return None;
        };
        Some(Self {
            id: Id::new(),
            texture: texture.clone(),
            src: surface.src(),
            geometry: surface.geometry(scale),
            transform: surface.transform(),
            alpha: surface.alpha(),
        })
    }
}

impl Element for SnapshotElement {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, BufferCoords> {
        self.src
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry
    }

    fn transform(&self) -> Transform {
        self.transform
    }

    fn alpha(&self) -> f32 {
        self.alpha
    }
}

impl RenderElement<GlesRenderer> for SnapshotElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        frame.render_texture_from_to(
            &self.texture,
            src,
            dst,
            damage,
            opaque_regions,
            self.transform,
            self.alpha,
            None,
            &[],
        )
    }
}

/// The picture of a window in the last frame, without any animation.
pub struct WindowSnapshot {
    rect: Rectangle<i32, Physical>,
    /// Front-to-back, at full opacity.
    elements: Vec<SnapshotElement>,
    floating: bool,
    border_color: Color32F,
    clip: bool,
    dim: f32,
    bare: bool,
}

impl WindowSnapshot {
    /// The disappearing window in `pose`.
    fn group(&self, pose: Pose) -> WindowGroup {
        WindowGroup {
            rect: self.rect,
            elements: self
                .elements
                .iter()
                .cloned()
                .map(|mut element| {
                    element.alpha *= pose.alpha as f32;
                    SoraRenderElement::Snapshot(element)
                })
                .collect(),
            floating: self.floating,
            border_color: self.border_color,
            fade: pose.alpha as f32,
            map: pose.map,
            clip: self.clip,
            dim: self.dim,
            bare: self.bare,
            // They close without a picture.
            menu: false,
        }
    }
}

/// The picture of a layer surface in the last frame, without any animation.
pub struct LayerSnapshot {
    /// Stacking order: 2 = top, 3 = overlay.
    order: u8,
    rect: Rectangle<i32, Physical>,
    elements: Vec<SnapshotElement>,
}

/// Puts a picture into `pose`.
fn posed(elements: &[SnapshotElement], pose: Pose) -> Vec<SoraRenderElement> {
    elements
        .iter()
        .cloned()
        .map(|mut element| {
            element.geometry = pose.map.rect(element.geometry);
            element.alpha *= pose.alpha as f32;
            SoraRenderElement::Snapshot(element)
        })
        .collect()
}

/// A window (or override-redirect surface) and its surface-tree elements.
pub struct WindowGroup {
    pub rect: Rectangle<i32, Physical>,
    /// Front-to-back elements of the surface tree.
    pub elements: Vec<SoraRenderElement>,
    pub floating: bool,
    pub border_color: Color32F,
    /// Opacity of the frame, shadow and blur; `elements` already have it.
    pub fade: f32,
    /// Where the animations put `rect` and `elements`.
    pub map: Affine,
    /// Cut the content off at `rect` (the window is still growing).
    pub clip: bool,
    /// Darkness of an inactive window, 0 to 1.
    pub dim: f32,
    /// Fullscreen: neither a frame nor round corners.
    pub bare: bool,
    /// An X11 menu or tooltip, which brings its own shape and shadow.
    pub menu: bool,
}

/// Renderer-side resources cached between frames.
#[derive(Clone)]
pub struct ProgramSet {
    pub kawase_down: GlesTexProgram,
    pub kawase_up: GlesTexProgram,
    pub corner_mask: GlesTexProgram,
    pub backdrop_mask: GlesTexProgram,
    pub border: GlesPixelProgram,
    pub shadow: GlesPixelProgram,
    pub tint: GlesTexProgram,
    pub rounded: GlesTexProgram,
}

pub struct RenderResources {
    /// `None` means shader compilation failed; rendering falls back to the
    /// plain compositor path instead of producing an empty frame.
    pub programs: Option<ProgramSet>,
    pub backdrop: Option<BackdropCache>,
    /// The whole picture, while the night light or the zoom needs it.
    finished: Option<GlesTexture>,
    /// The last frame of one of several nested screens.
    nested: Option<(Size<i32, Physical>, GlesRenderbuffer)>,
}

/// A fully built frame.
pub struct Scene {
    /// Layer surfaces below windows, front-to-back.
    pub background: Vec<SoraRenderElement>,
    /// Windows in back-to-front z-order.
    pub windows: Vec<WindowGroup>,
    /// Top/Overlay layers, lock surfaces and cursor, front-to-back.
    pub overlay: Vec<SoraRenderElement>,
    /// How many of `overlay` (the cursor) are in front of the switcher.
    pub in_front: usize,
    pub switcher: Option<SwitcherPanel>,
    pub overview: Option<OverviewPanel>,
    pub clear_color: Color32F,
    pub border_width: f32,
    pub border_radius: f32,
}

/// The window switcher, above everything but the cursor.
pub struct SwitcherPanel {
    rect: Rectangle<i32, Physical>,
    fade: f32,
    border_color: Color32F,
    /// Where each thumbnail is and the window drawn into it.
    cells: Vec<(Rectangle<i32, Physical>, WindowGroup)>,
    selected: usize,
}

/// The overview, above the windows and below bars.
pub struct OverviewPanel {
    output: Rectangle<i32, Physical>,
    border_color: Color32F,
    outline_color: Color32F,
    /// Workspaces; the marked one has the coloured frame.
    cells: Vec<Rectangle<i32, Physical>>,
    marked: usize,
    /// Windows, lowest first, with the cell each is cut off at.
    windows: Vec<(WindowGroup, Option<usize>)>,
    /// Marked one of `windows`.
    window: Option<usize>,
    /// The width of the frames, 0 while a workspace fills the output.
    frame: f32,
}

/// A scene whose background has already been rendered (and blurred) into a
/// texture, ready to be composited into the final framebuffer.
pub struct PreparedScene {
    pub scene: Scene,
    /// Sharp background layer rendered offscreen. `None` when the offscreen
    /// path failed; the background elements are then drawn directly.
    pub background: Option<GlesTexture>,
    /// Blurred copy of `background` used behind translucent windows. `None`
    /// when blur is disabled or a Kawase pass failed (safe fallback).
    pub blurred: Option<GlesTexture>,
    pub programs: Option<ProgramSet>,
    pub size: Size<i32, Physical>,
    /// The scene in one texture and what it is multiplied with.
    warm: Option<(GlesTexture, [f32; 3])>,
    /// The part of it that is shown, magnified.
    part: Option<Rectangle<f64, BufferCoords>>,
}

/// A full-screen render element used by the DRM output path; its `draw`
/// composites the prepared scene (background, blur, rounded windows).
pub struct SceneElement {
    prepared: PreparedScene,
    scale: Scale<f64>,
    id: Id,
    commit: CommitCounter,
}

impl SceneElement {
    pub fn new(prepared: PreparedScene, scale: Scale<f64>) -> Self {
        Self {
            prepared,
            scale,
            id: Id::new(),
            commit: CommitCounter::default(),
        }
    }
}

impl Element for SceneElement {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, BufferCoords> {
        Rectangle::from_size(Size::<f64, BufferCoords>::from((
            self.prepared.size.w as f64,
            self.prepared.size.h as f64,
        )))
    }
    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        Rectangle::from_size(self.prepared.size)
    }
}

impl RenderElement<GlesRenderer> for SceneElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, BufferCoords>,
        _dst: Rectangle<i32, Physical>,
        _damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        draw_final(frame, &self.prepared, self.scale)
    }
}

static RENDER_FALLBACK_WARNED: AtomicBool = AtomicBool::new(false);

fn warn_render_once(err: GlesError, message: &'static str) {
    if !RENDER_FALLBACK_WARNED.swap(true, Ordering::Relaxed) {
        tracing::warn!(error = ?err, "{message}");
    }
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

/// `from` at 0, `to` at 1.
fn blend(from: Rgba, to: Rgba, share: f32) -> Color32F {
    let mix = |from: f32, to: f32| from + (to - from) * share;
    Color32F::new(
        mix(from.r, to.r),
        mix(from.g, to.g),
        mix(from.b, to.b),
        mix(from.a, to.a),
    )
}

const KAWASE_DOWN: &str = r#"
//_DEFINES_
precision mediump float;
uniform sampler2D tex;
uniform float alpha;
uniform vec2 texel_size;
uniform vec2 half_pixel;
varying vec2 v_coords;
// Offscreen textures wrap (GL_REPEAT); keep taps off the opposite edge.
vec4 tap(vec2 uv) {
    return texture2D(tex, clamp(uv, half_pixel, vec2(1.0) - half_pixel));
}
void main() {
    vec2 uv = v_coords;
    vec2 o = texel_size;
    vec4 c = tap(uv) * 4.0;
    c += tap(uv + vec2(o.x, o.y));
    c += tap(uv + vec2(-o.x, o.y));
    c += tap(uv + vec2(o.x, -o.y));
    c += tap(uv + vec2(-o.x, -o.y));
    gl_FragColor = (c / 8.0) * alpha;
}
"#;

const KAWASE_UP: &str = r#"
//_DEFINES_
precision mediump float;
uniform sampler2D tex;
uniform float alpha;
uniform vec2 texel_size;
uniform vec2 half_pixel;
varying vec2 v_coords;
// Offscreen textures wrap (GL_REPEAT); keep taps off the opposite edge.
vec4 tap(vec2 uv) {
    return texture2D(tex, clamp(uv, half_pixel, vec2(1.0) - half_pixel));
}
void main() {
    vec2 uv = v_coords;
    vec2 o = texel_size;
    vec4 c = tap(uv + vec2(-o.x * 2.0, 0.0));
    c += tap(uv + vec2(o.x * 2.0, 0.0));
    c += tap(uv + vec2(0.0, -o.y * 2.0));
    c += tap(uv + vec2(0.0, o.y * 2.0));
    c += tap(uv + vec2(-o.x, o.y)) * 2.0;
    c += tap(uv + vec2(o.x, o.y)) * 2.0;
    c += tap(uv + vec2(-o.x, -o.y)) * 2.0;
    c += tap(uv + vec2(o.x, -o.y)) * 2.0;
    c += tap(uv) * 4.0;
    gl_FragColor = (c / 16.0) * alpha;
}
"#;

const TINT: &str = r#"
//_DEFINES_
precision mediump float;
uniform sampler2D tex;
uniform float alpha;
uniform vec3 tint;
varying vec2 v_coords;
void main() {
    gl_FragColor = texture2D(tex, v_coords) * vec4(tint, 1.0) * alpha;
}
"#;

/// The surfaces of a window without its corners. The place comes from the pixel of the
/// frame, as every surface has texture coordinates of its own. What hangs out of the
/// window, like a menu, stays whole.
const ROUNDED: &str = r#"
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
uniform vec2 rect_loc;
uniform vec2 rect_size;
uniform float radius;
varying vec2 v_coords;
void main() {
    vec2 p = abs(gl_FragCoord.xy - rect_loc - rect_size * 0.5);
    float r = min(radius, min(rect_size.x, rect_size.y) * 0.5);
    vec2 q = p - (rect_size * 0.5 - vec2(r));
    float mask = 1.0;
    if (q.x > 0.0 && q.y > 0.0 && q.x < r && q.y < r)
        mask = 1.0 - smoothstep(-0.75, 0.75, length(q) - r);
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    gl_FragColor = color * alpha * mask;
}
"#;

const CORNER_MASK: &str = r#"
//_DEFINES_
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D tex;
uniform float alpha;
uniform vec2 tex_size;
uniform vec2 rect_loc;
uniform vec2 rect_size;
uniform float radius;
varying vec2 v_coords;
float sd_round(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p - half_size) - (half_size - vec2(r));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
    // v_coords addresses the whole output-sized texture, not the window.
    vec2 p = v_coords * tex_size - rect_loc;
    float r = min(radius, min(rect_size.x, rect_size.y) * 0.5);
    float d = sd_round(p, rect_size * 0.5, r);
    float mask = smoothstep(-0.75, 0.75, d);
    if (mask <= 0.001) discard;
    // Offscreen textures are already premultiplied.
    gl_FragColor = texture2D(tex, v_coords) * mask * alpha;
}
"#;

const BACKDROP_MASK: &str = r#"
//_DEFINES_
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D tex;
uniform float alpha;
uniform vec2 tex_size;
uniform vec2 rect_loc;
uniform vec2 rect_size;
uniform float radius;
varying vec2 v_coords;
float sd_round(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p - half_size) - (half_size - vec2(r));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
    // v_coords addresses the whole output-sized texture, not the window.
    vec2 p = v_coords * tex_size - rect_loc;
    float r = min(radius, min(rect_size.x, rect_size.y) * 0.5);
    float d = sd_round(p, rect_size * 0.5, r);
    float mask = 1.0 - smoothstep(-0.75, 0.75, d);
    if (mask <= 0.001) discard;
    // Offscreen textures are already premultiplied.
    gl_FragColor = texture2D(tex, v_coords) * mask * alpha;
}
"#;

const BORDER_SHADER: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float alpha;
uniform float radius;
uniform float border_width;
uniform vec4 color;
varying vec2 v_coords;
float sd_round(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p - half_size) - (half_size - vec2(r));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
    vec2 p = v_coords * size;
    float r = min(radius, min(size.x, size.y) * 0.5);
    float d = sd_round(p, size * 0.5, r);
    float outer = 1.0 - smoothstep(-0.75, 0.75, d);
    float inner = 1.0 - smoothstep(-0.75, 0.75, d + max(border_width, 0.0));
    float mask = clamp(outer - inner, 0.0, 1.0) * alpha;
    if (mask <= 0.001) discard;
    gl_FragColor = vec4(color.rgb * color.a * mask, color.a * mask);
}
"#;

const SHADOW_SHADER: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float alpha;
uniform float pad;
uniform float radius;
varying vec2 v_coords;
float sd_round(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p - half_size) - (half_size - vec2(r));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
    // `size` is the window grown by `pad` on every side; measure the
    // distance from the window itself.
    vec2 inner = size - vec2(2.0 * pad);
    vec2 p = v_coords * size - vec2(pad);
    float r = min(radius, min(inner.x, inner.y) * 0.5);
    float d = sd_round(p, inner * 0.5, r);
    if (d <= 0.0) discard;
    float fall = 1.0 - smoothstep(0.0, max(pad, 0.001), d);
    float a = fall * 0.35 * alpha;
    gl_FragColor = vec4(0.0, 0.0, 0.0, a);
}
"#;

fn compile_programs(renderer: &mut GlesRenderer) -> Result<ProgramSet, GlesError> {
    let kawase_down = renderer.compile_custom_texture_shader(
        KAWASE_DOWN,
        &[
            UniformName::new("texel_size", UniformType::_2f),
            UniformName::new("half_pixel", UniformType::_2f),
        ],
    )?;
    let kawase_up = renderer.compile_custom_texture_shader(
        KAWASE_UP,
        &[
            UniformName::new("texel_size", UniformType::_2f),
            UniformName::new("half_pixel", UniformType::_2f),
        ],
    )?;
    let corner_mask = renderer.compile_custom_texture_shader(
        CORNER_MASK,
        &[
            UniformName::new("tex_size", UniformType::_2f),
            UniformName::new("rect_loc", UniformType::_2f),
            UniformName::new("rect_size", UniformType::_2f),
            UniformName::new("radius", UniformType::_1f),
        ],
    )?;
    let backdrop_mask = renderer.compile_custom_texture_shader(
        BACKDROP_MASK,
        &[
            UniformName::new("tex_size", UniformType::_2f),
            UniformName::new("rect_loc", UniformType::_2f),
            UniformName::new("rect_size", UniformType::_2f),
            UniformName::new("radius", UniformType::_1f),
        ],
    )?;
    let border = renderer.compile_custom_pixel_shader(
        BORDER_SHADER,
        &[
            UniformName::new("radius", UniformType::_1f),
            UniformName::new("border_width", UniformType::_1f),
            UniformName::new("color", UniformType::_4f),
        ],
    )?;
    let shadow = renderer.compile_custom_pixel_shader(
        SHADOW_SHADER,
        &[
            UniformName::new("pad", UniformType::_1f),
            UniformName::new("radius", UniformType::_1f),
        ],
    )?;
    let tint = renderer
        .compile_custom_texture_shader(TINT, &[UniformName::new("tint", UniformType::_3f)])?;
    let rounded = renderer.compile_custom_texture_shader(
        ROUNDED,
        &[
            UniformName::new("rect_loc", UniformType::_2f),
            UniformName::new("rect_size", UniformType::_2f),
            UniformName::new("radius", UniformType::_1f),
        ],
    )?;
    Ok(ProgramSet {
        kawase_down,
        kawase_up,
        corner_mask,
        backdrop_mask,
        border,
        shadow,
        tint,
        rounded,
    })
}

fn ensure_programs(state: &mut Sora, renderer: &mut GlesRenderer) -> Option<ProgramSet> {
    if state.render_resources.is_none() {
        let programs = match compile_programs(renderer) {
            Ok(programs) => Some(programs),
            Err(err) => {
                tracing::warn!(error = ?err, "failed to compile appearance shaders");
                None
            }
        };
        // Cache the failure too, so we do not recompile/log every frame.
        state.render_resources = Some(RenderResources {
            programs,
            backdrop: None,
            finished: None,
            nested: None,
        });
    }
    state
        .render_resources
        .as_ref()
        .and_then(|res| res.programs.clone())
}

/// Builds the scene for the active workspace (plus the outgoing workspace
/// while the switch animation runs). Returns `None` when nothing is damaged.
pub fn build_scene(
    state: &mut Sora,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    scale: Scale<f64>,
    render_debug: bool,
    draw_cursor: bool,
) -> Option<Scene> {
    let output = state.output.clone();
    let clear_color = clear_color(state);
    let appearance = state.config.appearance.clone();
    let active = state.active_workspace;
    let (anim_prev, anim_dir, anim_p) = match &state.ws_anim {
        Some(a) => (Some(a.prev), a.dir, a.spring.value),
        None => (None, 0.0, 1.0),
    };
    let in_scene = |ws: usize| ws == active || anim_prev == Some(ws);
    let animations = state.config.animations;
    let ws_style = animations.workspace_style;
    let ws_pose = |ws: usize| {
        if anim_prev.is_none() {
            return Pose::IDENTITY;
        }
        workspace_pose(ws_style, anim_p, ws == active, anim_dir, size)
    };
    // An own animation inside the one of the workspace.
    let in_workspace = |own: Pose, ws: usize| {
        let outer = ws_pose(ws);
        Pose {
            alpha: own.alpha * outer.alpha,
            map: own.map.then(outer.map),
        }
    };
    // Surface-tree origin, xdg window-geometry origin (which is placed on
    // the tile's top-left corner) and physical geometry size. CSD clients
    // report a geometry offset for their titlebar/shadow margins; rendering
    // the surface tree at `entry.loc` without compensating for it shifted
    // the content up and left an uncovered strip inside the SDF frame.
    let placement = |entry: &crate::state::WindowEntry| {
        let geometry = entry.geometry();
        let mut geom_size: Size<i32, Physical> = geometry.size.to_physical_precise_round(scale);
        if geom_size.w <= 0 || geom_size.h <= 0 {
            return None;
        }
        let mut tile_logical = entry.loc.to_f64();
        let mut clip = false;
        if let Some(motion) = entry.motion() {
            // A growing window is uncovered step by step: the client has
            // already drawn the final size, and stretching would blur it.
            let rect = motion.rect();
            tile_logical = rect.loc;
            let visible: Size<i32, Physical> = rect.size.to_physical_precise_round(scale);
            clip = visible.w < geom_size.w || visible.h < geom_size.h;
            geom_size.w = geom_size.w.min(visible.w);
            geom_size.h = geom_size.h.min(visible.h);
        }
        let tile_loc: Point<i32, Physical> = tile_logical.to_physical_precise_round(scale);
        let surface_loc: Point<i32, Physical> =
            (tile_logical - geometry.loc.to_f64()).to_physical_precise_round(scale);
        Some((tile_loc, surface_loc, geom_size, clip))
    };
    let mut damage: Option<Rectangle<i32, Physical>> = (state.full_damage
        || (state.pointer_damage && draw_cursor && !state.pointer_hidden))
        .then(|| Rectangle::from_size(size));
    for entry in state
        .windows
        .iter()
        .filter(|e| in_scene(e.workspace) && !e.minimized && !e.utility)
    {
        if !entry.dirty {
            continue;
        }
        let Some((tile_loc, _surface_loc, geom_size, _clip)) = placement(entry) else {
            continue;
        };
        let rect = Rectangle::new(tile_loc, geom_size);
        damage = Some(match damage {
            Some(acc) => acc.merge(rect),
            None => rect,
        });
    }
    // Its windows may be on other workspaces and still move in the thumbnails.
    if let Some(switcher) = &state.switcher
        && (state.windows.iter()).any(|e| e.dirty && switcher.windows.contains(&e.id))
    {
        damage = Some(Rectangle::from_size(size));
    }
    if state.overview.is_some() && state.windows.iter().any(|entry| entry.dirty) {
        damage = Some(Rectangle::from_size(size));
    }
    damage?;

    let focused = state.focused;
    let locked = state.locked;
    let mut background: Vec<SoraRenderElement> = Vec::new();
    let mut overlay: Vec<SoraRenderElement> = Vec::new();
    // With the workspace each one is on.
    let mut windows: Vec<(usize, WindowGroup)> = Vec::new();

    // Cursor is topmost (front-to-back list: cursor first).
    if draw_cursor && !state.pointer_hidden {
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
                    let cursor_elements: Vec<SoraRenderElement> = render_elements_from_surface_tree(
                        renderer,
                        &surface,
                        loc,
                        scale,
                        1.0,
                        Kind::Cursor,
                    );
                    overlay.extend(cursor_elements);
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
                    if let Ok(element) =
                        MemoryRenderBufferRenderElement::<GlesRenderer>::from_buffer(
                            renderer,
                            loc,
                            buffer,
                            Some(1.0),
                            None,
                            None,
                            Kind::Cursor,
                        )
                    {
                        overlay.push(SoraRenderElement::Memory(element));
                    }
                }
            }
        }
    }

    let cursor_elements = overlay.len();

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
                Ok(Some(el)) => overlay.push(SoraRenderElement::Surface(el)),
                Ok(None) => {}
                Err(err) => tracing::warn!(error = ?err, "lock surface render failed"),
            }
        }
    }

    // Layer surfaces, collected with their stacking order.
    let mut layer_below: Vec<(u8, usize, Vec<SoraRenderElement>)> = Vec::new();
    let mut layer_above: Vec<(u8, usize, Vec<SoraRenderElement>)> = Vec::new();
    // While locked only lock surfaces and the cursor may reach the screen (or
    // a screencopy client), even before the locker has drawn its first frame.
    let fullscreen = state.fullscreen_active();
    if !locked {
        let map = layer_map_for_output(&output);
        for (index, layer) in map.layers().enumerate() {
            let Some(geom) = map.layer_geometry(layer) else {
                continue;
            };
            if geom.size.w <= 0 || geom.size.h <= 0 {
                continue;
            }
            let loc = geom.loc.to_physical_precise_round(scale);
            let mut layer_elements: Vec<SoraRenderElement> =
                AsRenderElements::render_elements(layer, renderer, loc, scale, 1.0);
            let order = match layer.layer() {
                WlrLayer::Background => 0,
                WlrLayer::Bottom => 1,
                WlrLayer::Top => 2,
                WlrLayer::Overlay => 3,
            };
            if let Some(fx) = state
                .layer_fx
                .iter_mut()
                .find(|fx| fx.surface == *layer.wl_surface())
            {
                let rect = Rectangle::new(loc, geom.size.to_physical_precise_round(scale));
                let pose = fx.animation.pose(fx.progress.value, rect, size);
                fx.snapshot = None;
                if animations.layer_close.enabled && fx.animated || pose != Pose::IDENTITY {
                    let snapshot = LayerSnapshot {
                        order,
                        rect,
                        elements: layer_elements
                            .iter()
                            .filter_map(|element| SnapshotElement::new(element, scale))
                            .collect(),
                    };
                    if pose != Pose::IDENTITY {
                        layer_elements = posed(&snapshot.elements, pose);
                    }
                    fx.snapshot = Some(snapshot);
                }
            }
            if order <= 1 {
                layer_below.push((order, index, layer_elements));
            } else if !(fullscreen && crate::state::below_fullscreen(layer)) {
                layer_above.push((order, index, layer_elements));
            }
        }
    }

    if !locked {
        for closing in &state.closing_layers {
            let snapshot = &closing.snapshot;
            let pose = closing
                .animation
                .pose(closing.progress.value, snapshot.rect, size);
            // Below its live siblings, which may already have replaced it.
            layer_above.push((snapshot.order, 0, posed(&snapshot.elements, pose)));
        }
    }

    // Top/Overlay layers sit above windows but below lock/cursor.
    layer_above
        .sort_by_key(|(order, index, _)| (std::cmp::Reverse(*order), std::cmp::Reverse(*index)));
    let mut top_elements: Vec<SoraRenderElement> = Vec::new();
    for (_, _, layer_elements) in layer_above {
        top_elements.extend(layer_elements);
    }
    // Insert top layers after cursor/lock in the front-to-back overlay list:
    // overlay currently = [cursor, lock...], so append top layers at the end
    // (they are behind cursor/lock).
    overlay.extend(top_elements);

    // Closed tiles fade out below the neighbours that take their place.
    let closing = |floating: bool| {
        state
            .closing
            .iter()
            .filter(move |c| !locked && in_scene(c.workspace) && c.snapshot.floating == floating)
            .map(|c| {
                let pose = c.animation.pose(c.progress.value, c.snapshot.rect, size);
                let group = c.snapshot.group(in_workspace(pose, c.workspace));
                (c.workspace, group)
            })
            .collect::<Vec<_>>()
    };
    windows.extend(closing(false));
    let closing_floating = closing(true);

    // Windows (state.windows is back-to-front z-order).
    for entry in state
        .windows
        .iter_mut()
        .filter(|e| !locked && in_scene(e.workspace) && !e.minimized && !e.utility)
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
        let Some((tile_loc, surface_loc, geom_size, clip)) = placement(entry) else {
            // Unmapped: nothing that a closing animation could show.
            entry.snapshot = None;
            continue;
        };
        let rect = Rectangle::new(tile_loc, geom_size);
        let own = entry.fx.appear.pose(entry.alpha.value, rect, size);
        let mut pose = if entry.stays() {
            own
        } else {
            in_workspace(own, entry.workspace)
        };
        let pulse = entry.fx.pulse(&animations);
        if pulse != 1.0 {
            pose.map = Affine::scaled((pulse, pulse), center(rect)).then(pose.map);
        }
        let opacity = entry.opacity * appearance.opacity;
        let alpha = pose.alpha as f32 * opacity;
        let surface_elements: Vec<SoraRenderElement> =
            AsRenderElements::render_elements(&entry.window, renderer, surface_loc, scale, alpha);
        let border_color = blend(
            appearance.inactive_border_color,
            appearance.active_border_color,
            entry.fx.border_mix(focused == Some(entry.id), &animations),
        );
        let dim = entry.fx.dim();
        // An invisible frame says nothing about the window's own opacity.
        if pose.alpha > 0.01 {
            entry.snapshot = Some(WindowSnapshot {
                rect,
                elements: surface_elements
                    .iter()
                    .filter_map(|element| SnapshotElement::new(element, scale))
                    .map(|mut element| {
                        element.alpha /= pose.alpha as f32;
                        element
                    })
                    .collect(),
                floating: entry.floating,
                border_color,
                clip,
                dim,
                bare: entry.fullscreen,
            });
        }
        windows.push((
            entry.workspace,
            WindowGroup {
                rect,
                elements: surface_elements,
                floating: entry.floating,
                border_color,
                fade: pose.alpha as f32,
                map: pose.map,
                clip,
                dim,
                bare: entry.fullscreen,
                menu: entry.override_redirect,
            },
        ));
    }
    windows.extend(closing_floating);
    if anim_prev.is_some() {
        // Stable: the order within a workspace stays.
        windows.sort_by_key(|(ws, _)| in_front(ws_style, *ws == active, anim_dir));
    }
    let windows = windows.into_iter().map(|(_, group)| group).collect();

    // Background layers, front-to-back.
    layer_below
        .sort_by_key(|(order, index, _)| (std::cmp::Reverse(*order), std::cmp::Reverse(*index)));
    for (_, _, layer_elements) in layer_below {
        background.extend(layer_elements);
    }

    let switcher = switcher_panel(state, renderer, scale);
    let overview = overview_panel(state, renderer, scale);

    Some(Scene {
        background,
        windows,
        overlay,
        in_front: cursor_elements,
        switcher,
        overview,
        clear_color,
        border_width: scale.x as f32 * appearance.border_width as f32,
        border_radius: scale.x as f32 * appearance.border_radius as f32,
    })
}

/// The thumbnails of the open switcher: the live surfaces, drawn smaller.
fn switcher_panel(
    state: &Sora,
    renderer: &mut GlesRenderer,
    scale: Scale<f64>,
) -> Option<SwitcherPanel> {
    let switcher = state.switcher.as_ref().filter(|_| !state.locked)?;
    let fade = switcher.visibility() as f32;
    if fade <= 0.0 {
        return None;
    }
    let (panel, places) = state.switcher_cells()?;
    let appearance = &state.config.appearance;
    let border_color = color(appearance.active_border_color);
    let mut cells = Vec::new();
    for (id, place) in switcher.windows.iter().zip(places) {
        let cell: Rectangle<i32, Physical> = place.to_physical_precise_round(scale);
        let entry = state.windows.iter().find(|entry| entry.id == *id)?;
        let geometry = entry.window.geometry();
        let size: Size<i32, Physical> = geometry.size.to_physical_precise_round(scale);
        let origin =
            Point::<f64, smithay::utils::Logical>::from((0.0, 0.0)) - geometry.loc.to_f64();
        let elements = AsRenderElements::render_elements(
            &entry.window,
            renderer,
            origin.to_physical_precise_round(scale),
            scale,
            entry.opacity * appearance.opacity * fade,
        );
        // Whole and in the middle; unusual shapes leave a margin.
        let zoom = (cell.size.w as f64 / size.w.max(1) as f64)
            .min(cell.size.h as f64 / size.h.max(1) as f64);
        let shift = (
            cell.loc.x as f64 + (cell.size.w as f64 - size.w as f64 * zoom) / 2.0,
            cell.loc.y as f64 + (cell.size.h as f64 - size.h as f64 * zoom) / 2.0,
        );
        cells.push((
            cell,
            WindowGroup {
                rect: Rectangle::from_size(size),
                elements,
                floating: false,
                border_color,
                fade,
                map: Affine::scaled((zoom, zoom), (0.0, 0.0))
                    .then(Affine::shifted(shift.0, shift.1)),
                clip: true,
                dim: 0.0,
                bare: false,
                menu: false,
            },
        ));
    }
    Some(SwitcherPanel {
        rect: panel.to_physical_precise_round(scale),
        fade,
        border_color,
        cells,
        selected: switcher.selected,
    })
}

fn overview_panel(
    state: &Sora,
    renderer: &mut GlesRenderer,
    scale: Scale<f64>,
) -> Option<OverviewPanel> {
    let overview = state.overview.as_ref().filter(|_| !state.locked)?;
    let appearance = &state.config.appearance;
    let places = state.overview_places();
    let cells = places
        .iter()
        .map(|place| place.to_physical_precise_round(scale))
        .collect();
    let mut windows = Vec::new();
    let mut marked = None;
    for mini in state.overview_windows(&places) {
        let Some(entry) = (state.windows.iter()).find(|entry| entry.id == mini.window) else {
            continue;
        };
        let geometry = entry.window.geometry();
        let size: Size<i32, Physical> = geometry.size.to_physical_precise_round(scale);
        if size.w <= 0 || size.h <= 0 {
            continue;
        }
        let origin =
            Point::<f64, smithay::utils::Logical>::from((0.0, 0.0)) - geometry.loc.to_f64();
        let elements = AsRenderElements::render_elements(
            &entry.window,
            renderer,
            origin.to_physical_precise_round(scale),
            scale,
            entry.opacity * appearance.opacity,
        );
        if overview.window == Some(mini.window) {
            marked = Some(windows.len());
        }
        let rect: Rectangle<f64, Physical> = mini.rect.to_physical(scale);
        let zoom = (rect.size.w / size.w as f64, rect.size.h / size.h as f64);
        windows.push((
            WindowGroup {
                rect: Rectangle::from_size(size),
                elements,
                floating: entry.floating,
                border_color: color(appearance.inactive_border_color),
                fade: 1.0,
                map: Affine::scaled(zoom, (0.0, 0.0)).then(Affine::shifted(rect.loc.x, rect.loc.y)),
                clip: true,
                dim: 0.0,
                bare: false,
                menu: false,
            },
            mini.cell,
        ));
    }
    let output: Size<i32, Physical> = state.output_size.to_physical_precise_round(scale);
    Some(OverviewPanel {
        output: Rectangle::from_size(output),
        border_color: color(appearance.active_border_color),
        outline_color: color(appearance.inactive_border_color),
        cells,
        marked: overview.workspace,
        windows,
        window: marked,
        frame: (2.0 * scale.x * overview.zoom.value.clamp(0.0, 1.0)) as f32,
    })
}

/// A rounded frame of `width`, or a filled box if that is more than there is.
fn draw_frame(
    frame: &mut GlesFrame<'_, '_>,
    programs: &ProgramSet,
    rect: Rectangle<i32, Physical>,
    (radius, width): (f32, f32),
    (color, fade): (Color32F, f32),
) -> Result<(), GlesError> {
    let size = Size::<i32, BufferCoords>::from((rect.size.w, rect.size.h));
    frame.render_pixel_shader_to(
        &programs.border,
        Rectangle::from_size(size.to_f64()),
        rect,
        size,
        Some(&[Rectangle::from_size(rect.size)]),
        fade,
        &[
            Uniform::new("radius", UniformValue::_1f(radius)),
            Uniform::new("border_width", UniformValue::_1f(width)),
            Uniform::new(
                "color",
                UniformValue::_4f(color.r(), color.g(), color.b(), color.a()),
            ),
        ],
    )
}

fn draw_overview(
    frame: &mut GlesFrame<'_, '_>,
    panel: &OverviewPanel,
    scene: &Scene,
    wallpaper: Option<&GlesTexture>,
    programs: Option<&ProgramSet>,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let c = scene.clear_color;
    frame.clear(Color32F::new(c.r(), c.g(), c.b(), 1.0), &[panel.output])?;
    for cell in &panel.cells {
        if let Some(wallpaper) = wallpaper {
            frame.render_texture_from_to(
                wallpaper,
                Rectangle::from_size(wallpaper.size().to_f64()),
                *cell,
                &[Rectangle::from_size(cell.size)],
                &[],
                Transform::Normal,
                1.0,
                None,
                &[],
            )?;
        }
    }
    let around = |rect: Rectangle<i32, Physical>, by: i32| {
        Rectangle::new(
            rect.loc - Point::from((by, by)),
            rect.size + Size::from((by * 2, by * 2)),
        )
    };
    let width = panel.frame;
    // Around the cells, so a window that is dragged goes over them.
    if let Some(programs) = programs.filter(|_| width > 0.0) {
        for (index, cell) in panel.cells.iter().enumerate() {
            let (color, width) = if panel.marked == index {
                (panel.border_color, width * 1.5)
            } else {
                (panel.outline_color, width)
            };
            let rect = around(*cell, width.ceil() as i32);
            draw_frame(frame, programs, rect, (0.0, width), (color, 1.0))?;
        }
    }
    for (index, (window, cell)) in panel.windows.iter().enumerate() {
        let whole = window.map.rect(window.rect);
        let clip = match cell.and_then(|cell| panel.cells.get(cell)) {
            Some(cell) => whole.intersection(*cell),
            None => Some(whole),
        };
        let Some(clip) = clip else { continue };
        let map = |rect| window.map.rect(rect);
        let radius = window.radius(scene.border_radius);
        with_corners(frame, programs, whole, radius, panel.output.size, |frame| {
            draw_mapped(frame, &window.elements, scale, map, Some(clip))
        })?;
        // One that reaches out of its workspace is cut off straight.
        let radius = if clip == whole { radius } else { 0.0 };
        if let Some(programs) = programs.filter(|_| width > 0.0) {
            let (color, width) = if panel.window == Some(index) {
                (panel.border_color, width)
            } else {
                (panel.outline_color, width / 2.0)
            };
            draw_frame(
                frame,
                programs,
                clip,
                (radius, width.max(1.0)),
                (color, 1.0),
            )?;
        }
    }
    Ok(())
}

/// Everything above the windows, with the overview below bars and the switcher
/// above them.
fn draw_overlay(
    frame: &mut GlesFrame<'_, '_>,
    scene: &Scene,
    wallpaper: Option<&GlesTexture>,
    programs: Option<&ProgramSet>,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let (front, behind) = scene.overlay.split_at(scene.in_front);
    if let Some(panel) = &scene.overview {
        draw_overview(frame, panel, scene, wallpaper, programs, scale)?;
    }
    draw_elements(frame, behind, scale)?;
    if let Some(panel) = &scene.switcher {
        let filled = f32::MAX.sqrt();
        let c = scene.clear_color;
        let back = Color32F::new(c.r(), c.g(), c.b(), 0.92);
        let border = scene.border_width.max(scale.x as f32);
        match programs {
            Some(programs) => {
                let radius = scene.border_radius;
                let color = (back, panel.fade);
                draw_frame(frame, programs, panel.rect, (radius, filled), color)?;
                let color = (panel.border_color, panel.fade);
                draw_frame(frame, programs, panel.rect, (radius, border), color)?;
            }
            None => {
                let all = [Rectangle::from_size(panel.rect.size)];
                Frame::draw_solid(frame, panel.rect, &all, back * panel.fade)?;
            }
        }
        for (index, (cell, window)) in panel.cells.iter().enumerate() {
            draw_group(frame, window, scale)?;
            if index != panel.selected {
                continue;
            }
            let distance = (4.0 * scale.x).round() as i32;
            let around = Rectangle::new(
                cell.loc - Point::from((distance, distance)),
                cell.size + Size::from((distance * 2, distance * 2)),
            );
            let width = (3.0 * scale.x).round() as f32;
            if let Some(programs) = programs {
                let color = (panel.border_color, panel.fade);
                draw_frame(frame, programs, around, (0.0, width), color)?;
            }
        }
    }
    draw_elements(frame, front, scale)
}

fn draw_elements(
    frame: &mut GlesFrame<'_, '_>,
    elements: &[SoraRenderElement],
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    draw_mapped(frame, elements, scale, |geometry| geometry, None)
}

/// Cuts the corners off everything that `draw` puts on the frame as a texture.
fn with_corners<'a, 'b>(
    frame: &mut GlesFrame<'a, 'b>,
    programs: Option<&ProgramSet>,
    rect: Rectangle<i32, Physical>,
    radius: f32,
    size: Size<i32, Physical>,
    draw: impl FnOnce(&mut GlesFrame<'a, 'b>) -> Result<(), GlesError>,
) -> Result<(), GlesError> {
    let Some(programs) = programs.filter(|_| radius > 0.0) else {
        return draw(frame);
    };
    // Where the rectangle is in the buffer, whose first line is at the bottom of the
    // coordinates of the shader.
    let rect = frame.transformation().transform_rect_in(rect, &size);
    let vec2 = |x: i32, y: i32| UniformValue::_2f(x as f32, y as f32);
    frame.override_default_tex_program(
        programs.rounded.clone(),
        vec![
            Uniform::new("rect_loc", vec2(rect.loc.x, rect.loc.y)),
            Uniform::new("rect_size", vec2(rect.size.w, rect.size.h)),
            Uniform::new("radius", UniformValue::_1f(radius)),
        ],
    );
    let drawn = draw(frame);
    frame.clear_tex_program_override();
    drawn
}

impl WindowGroup {
    /// The radius of the corners as large as the window is drawn.
    fn radius(&self, radius: f32) -> f32 {
        let drawn = self.map.rect(self.rect).size.w as f32;
        radius * drawn / self.rect.size.w.max(1) as f32
    }

    /// Something in it is a plain colour, which no texture shader reaches.
    fn has_solid(&self) -> bool {
        self.elements.iter().any(|element| match element {
            SoraRenderElement::Solid(_) => true,
            SoraRenderElement::Surface(surface) => {
                matches!(surface.texture(), WaylandSurfaceTexture::SolidColor(_))
            }
            _ => false,
        })
    }
}

/// Draws a window's surfaces, placed and clipped as its group demands.
fn draw_group(
    frame: &mut GlesFrame<'_, '_>,
    group: &WindowGroup,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let map = |rect| group.map.rect(rect);
    let clip = group.clip.then(|| map(group.rect));
    draw_mapped(frame, &group.elements, scale, map, clip)
}

fn draw_mapped(
    frame: &mut GlesFrame<'_, '_>,
    elements: &[SoraRenderElement],
    scale: Scale<f64>,
    map: impl Fn(Rectangle<i32, Physical>) -> Rectangle<i32, Physical>,
    clip: Option<Rectangle<i32, Physical>>,
) -> Result<(), GlesError> {
    for element in elements.iter().rev() {
        let geometry = map(element.geometry(scale));
        if geometry.size.w <= 0 || geometry.size.h <= 0 {
            continue;
        }
        let src = element.src();
        // Only the damaged part of an element is drawn, which clips it.
        let mut damage = [Rectangle::from_size(geometry.size)];
        if let Some(clip) = clip {
            let Some(mut visible) = geometry.intersection(clip) else {
                continue;
            };
            visible.loc -= geometry.loc;
            damage = [visible];
        }
        RenderElement::<GlesRenderer>::draw(element, frame, src, geometry, &damage, &[])?;
    }
    Ok(())
}

/// Identity, content version and placement of one background element.
type ElementKey = (
    Id,
    CommitCounter,
    Rectangle<i32, Physical>,
    Rectangle<f64, BufferCoords>,
    f32,
);

/// Everything the rendered background depends on. While it stays equal the
/// cached textures are reused as they are.
#[derive(PartialEq)]
struct BackdropKey {
    elements: Vec<ElementKey>,
    clear_color: Color32F,
}

impl BackdropKey {
    fn new(scene: &Scene, scale: Scale<f64>) -> Self {
        Self {
            elements: scene
                .background
                .iter()
                .map(|element| {
                    (
                        element.id().clone(),
                        element.current_commit(),
                        element.geometry(scale),
                        element.src(),
                        element.alpha(),
                    )
                })
                .collect(),
            clear_color: scene.clear_color,
        }
    }
}

/// Offscreen background and Kawase textures kept between frames. Textures
/// are allocated once per output size, contents redrawn only on change.
pub struct BackdropCache {
    size: Size<i32, Physical>,
    base: GlesTexture,
    /// `None` while `base` has no valid contents.
    key: Option<BackdropKey>,
    blur: Option<BlurChain>,
}

struct BlurChain {
    /// Render targets in pass order; the last one is the full-size result.
    targets: Vec<GlesTexture>,
    levels: usize,
    /// Blur radius of the current contents, `None` when stale.
    radius: Option<i32>,
}

fn offscreen_texture(
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
) -> Result<GlesTexture, GlesError> {
    Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, (size.w, size.h).into())
}

impl BackdropCache {
    fn new(renderer: &mut GlesRenderer, size: Size<i32, Physical>) -> Result<Self, GlesError> {
        Ok(Self {
            size,
            base: offscreen_texture(renderer, size)?,
            key: None,
            blur: None,
        })
    }

    /// Redraws the sharp background if anything in it changed.
    fn update_base(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &Scene,
        scale: Scale<f64>,
    ) -> Result<(), GlesError> {
        let key = BackdropKey::new(scene, scale);
        if self.key.as_ref() == Some(&key) {
            return Ok(());
        }
        // Stay invalid if drawing fails half-way.
        self.key = None;
        if let Some(blur) = &mut self.blur {
            blur.radius = None;
        }
        let mut framebuffer = renderer.bind(&mut self.base)?;
        // Offscreen FBO targets use Transform::Normal (Flipped180 belongs to
        // the window/surface swapchain path). Using Flipped180 here inverted
        // the background texture vertically relative to the later Normal
        // sampling, which displaced backdrop/corner samples.
        let mut frame = renderer.render(&mut framebuffer, self.size, Transform::Normal)?;
        frame.clear(scene.clear_color, &[Rectangle::from_size(self.size)])?;
        draw_elements(&mut frame, &scene.background, scale)?;
        let _ = frame.finish()?;
        self.key = Some(key);
        Ok(())
    }

    /// Returns the blurred copy of `base`, re-running the passes only when
    /// the background or the blur settings changed.
    fn update_blur(
        &mut self,
        renderer: &mut GlesRenderer,
        appearance: &AppearanceConfig,
        programs: &ProgramSet,
    ) -> Result<GlesTexture, GlesError> {
        let levels = appearance.blur_passes.clamp(1, 4) as usize;
        let mut chain = match self.blur.take() {
            Some(chain) if chain.levels == levels => chain,
            _ => BlurChain::new(renderer, self.size, levels)?,
        };
        if chain.radius != Some(appearance.blur_radius) {
            // On error the chain is dropped and rebuilt next time.
            chain.render(renderer, &self.base, appearance.blur_radius, programs)?;
        }
        let result = chain.targets[chain.targets.len() - 1].clone();
        self.blur = Some(chain);
        Ok(result)
    }
}

impl BlurChain {
    fn new(
        renderer: &mut GlesRenderer,
        size: Size<i32, Physical>,
        levels: usize,
    ) -> Result<Self, GlesError> {
        let targets = (1..=levels)
            .chain((0..levels).rev())
            .map(|level| {
                let level_size = ((size.w >> level).max(1), (size.h >> level).max(1));
                offscreen_texture(renderer, level_size.into())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            targets,
            levels,
            radius: None,
        })
    }

    /// Runs the Dual Kawase passes: `levels` down, then `levels` up.
    fn render(
        &mut self,
        renderer: &mut GlesRenderer,
        base: &GlesTexture,
        radius: i32,
        programs: &ProgramSet,
    ) -> Result<(), GlesError> {
        self.radius = None;
        let factor = (radius.max(1) as f32 / 12.0).clamp(0.5, 8.0);
        let mut source = base.clone();
        for (pass, target) in self.targets.iter_mut().enumerate() {
            let src_size = source.size();
            let size = Size::<i32, Physical>::from((target.size().w, target.size().h));
            // Offsets are measured in texels of the larger texture.
            let (program, texel_of) = if pass < self.levels {
                (&programs.kawase_down, (src_size.w, src_size.h))
            } else {
                (&programs.kawase_up, (size.w, size.h))
            };
            let texel = UniformValue::_2f(
                factor * 0.5 / texel_of.0.max(1) as f32,
                factor * 0.5 / texel_of.1.max(1) as f32,
            );
            let full = Rectangle::from_size(size);
            let mut framebuffer = renderer.bind(target)?;
            let mut frame = renderer.render(&mut framebuffer, size, Transform::Normal)?;
            // Passes are blended and the target still holds the last result.
            frame.clear(Color32F::TRANSPARENT, &[full])?;
            frame.render_texture_from_to(
                &source,
                Rectangle::from_size(src_size.to_f64()),
                full,
                &[full],
                &[],
                Transform::Normal,
                1.0,
                Some(program),
                &[
                    Uniform::new("texel_size", texel),
                    Uniform::new("half_pixel", half_pixel(src_size)),
                ],
            )?;
            let _ = frame.finish()?;
            drop(framebuffer);
            source = target.clone();
        }
        self.radius = Some(radius);
        Ok(())
    }
}

/// Half a texel of a `size` texture, in texture coordinates.
fn half_pixel(size: Size<i32, BufferCoords>) -> UniformValue {
    UniformValue::_2f(0.5 / size.w.max(1) as f32, 0.5 / size.h.max(1) as f32)
}

/// Uniforms shared by the window-shaped masks sampling `texture`.
fn mask_uniforms(
    texture: &GlesTexture,
    rect: Rectangle<i32, Physical>,
    radius: f32,
) -> [Uniform<'static>; 4] {
    let tex_size = texture.size();
    [
        Uniform::new(
            "tex_size",
            UniformValue::_2f(tex_size.w as f32, tex_size.h as f32),
        ),
        Uniform::new(
            "rect_loc",
            UniformValue::_2f(rect.loc.x as f32, rect.loc.y as f32),
        ),
        Uniform::new(
            "rect_size",
            UniformValue::_2f(rect.size.w as f32, rect.size.h as f32),
        ),
        Uniform::new("radius", UniformValue::_1f(radius)),
    ]
}

/// Builds the scene and renders its background layer (and, when enabled,
/// the blurred copy) into offscreen textures. Never aborts the frame when
/// an effect fails: it logs once and returns a fallback prepared scene.
pub fn prepare_scene(
    state: &mut Sora,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    scale: Scale<f64>,
    render_debug: bool,
    draw_cursor: bool,
) -> Option<PreparedScene> {
    let programs = ensure_programs(state, renderer);
    let scene = build_scene(state, renderer, size, scale, render_debug, draw_cursor)?;
    let appearance = state.config.appearance.clone();
    let wants_blur = appearance.blur_enabled && !scene.background.is_empty();
    let mut error = None;
    let mut background = None;
    let mut blurred = None;
    if let Some(resources) = state.render_resources.as_mut() {
        // Taken out of the resources so that a failure drops it.
        let cache = match resources.backdrop.take() {
            Some(cache) if cache.size == size => Ok(cache),
            _ => BackdropCache::new(renderer, size),
        };
        let base = cache.and_then(|mut cache| {
            cache.update_base(renderer, &scene, scale)?;
            Ok(cache)
        });
        match base {
            Ok(mut cache) => {
                background = Some(cache.base.clone());
                if !appearance.blur_enabled {
                    cache.blur = None;
                } else if wants_blur && let Some(programs) = &programs {
                    match cache.update_blur(renderer, &appearance, programs) {
                        Ok(texture) => blurred = Some(texture),
                        Err(err) => error = Some((err, "blur failed; continuing without blur")),
                    }
                }
                resources.backdrop = Some(cache);
            }
            Err(err) => {
                error = Some((err, "offscreen background failed; drawing it directly"));
            }
        }
    }
    if let Some((err, message)) = error
        && !state.render_fallback_logged
    {
        state.render_fallback_logged = true;
        tracing::warn!(error = ?err, "{message}");
    }
    Some(PreparedScene {
        scene,
        background,
        blurred,
        programs,
        size,
        warm: None,
        part: None,
    })
}

/// Draws the whole scene into a texture for the night light. After the
/// screenshots: these keep the true colours.
pub fn warm_scene(
    state: &mut Sora,
    renderer: &mut GlesRenderer,
    prepared: &mut PreparedScene,
    scale: Scale<f64>,
) {
    let tint = state.night_tint();
    let zoomed = state.zoomed_part(prepared.size);
    let Some(resources) = state.render_resources.as_mut() else {
        return;
    };
    let kept = resources.finished.take();
    if (tint.is_none() && zoomed.is_none()) || prepared.programs.is_none() {
        return;
    }
    let size = prepared.size;
    let draw = |renderer: &mut GlesRenderer| -> Result<GlesTexture, GlesError> {
        let mut texture = match kept {
            Some(texture) if (texture.size().w, texture.size().h) == (size.w, size.h) => texture,
            _ => offscreen_texture(renderer, size)?,
        };
        let mut framebuffer = renderer.bind(&mut texture)?;
        let mut frame = renderer.render(&mut framebuffer, size, Transform::Normal)?;
        draw_prepared(&mut frame, prepared, scale)?;
        let _ = frame.finish()?;
        drop(framebuffer);
        Ok(texture)
    };
    match draw(renderer) {
        Ok(texture) => {
            resources.finished = Some(texture.clone());
            prepared.warm = Some((texture, tint.unwrap_or([1.0; 3])));
            prepared.part = zoomed;
        }
        Err(err) => warn_render_once(
            err,
            "night light or zoom failed; the picture stays as it is",
        ),
    }
}

/// The last step of a frame: the scene, or its texture with the night light.
pub fn draw_final(
    frame: &mut GlesFrame<'_, '_>,
    prepared: &PreparedScene,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let full = Rectangle::from_size(prepared.size);
    let drawn = match (&prepared.warm, &prepared.programs) {
        (Some((texture, [r, g, b])), Some(programs)) => {
            frame.clear(Color32F::BLACK, &[full]).and_then(|()| {
                frame.render_texture_from_to(
                    texture,
                    (prepared.part)
                        .unwrap_or_else(|| Rectangle::from_size(texture.size().to_f64())),
                    full,
                    &[full],
                    &[],
                    Transform::Normal,
                    1.0,
                    Some(&programs.tint),
                    &[Uniform::new("tint", UniformValue::_3f(*r, *g, *b))],
                )
            })
        }
        _ => draw_prepared(frame, prepared, scale),
    };
    drawn.or_else(|err| {
        // Never leave a DRM commit empty because an effect failed: clear and
        // draw the plain scene without blur/SDF effects.
        warn_render_once(
            err,
            "effect compositing failed, falling back to plain frame",
        );
        draw_plain(frame, &prepared.scene, prepared.size, scale)
    })
}

/// Plain compositor path used as a last-resort fallback when a custom effect
/// fails: clear the frame and draw layers, windows and overlays without blur,
/// rounded corners, borders or shadows.
pub fn draw_plain(
    frame: &mut GlesFrame<'_, '_>,
    scene: &Scene,
    size: Size<i32, Physical>,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let full = Rectangle::from_size(size);
    frame.clear(scene.clear_color, &[full])?;
    draw_elements(frame, &scene.background, scale)?;
    for group in &scene.windows {
        draw_group(frame, group, scale)?;
    }
    draw_overlay(frame, scene, None, None, scale)
}

/// Draws a prepared scene into an active GLES frame.
pub fn draw_prepared(
    frame: &mut GlesFrame<'_, '_>,
    prepared: &PreparedScene,
    scale: Scale<f64>,
) -> Result<(), GlesError> {
    let size = prepared.size;
    let full = Rectangle::from_size(size);
    // Base: sharp background texture, or direct background elements if the
    // offscreen path failed.
    let has_background = if let Some(background) = &prepared.background {
        // The texture is blended: a translucent background color must not
        // accumulate on top of the previous contents of the swapchain buffer.
        frame.clear(Color32F::TRANSPARENT, &[full])?;
        frame.render_texture_from_to(
            background,
            Rectangle::from_size(background.size().to_f64()),
            full,
            &[full],
            &[],
            Transform::Normal,
            1.0,
            None,
            &[],
        )?;
        true
    } else {
        frame.clear(prepared.scene.clear_color, &[full])?;
        draw_elements(frame, &prepared.scene.background, scale)?;
        false
    };

    for group in &prepared.scene.windows {
        let (radius, border_width) = match group.bare || group.menu {
            true => (0.0, 0.0),
            false => (prepared.scene.border_radius, prepared.scene.border_width),
        };
        let rect = group.map.rect(group.rect);
        if rect.size.w <= 0 || rect.size.h <= 0 {
            continue;
        }
        let src = Rectangle::new(
            Point::<f64, BufferCoords>::from((rect.loc.x as f64, rect.loc.y as f64)),
            Size::<f64, BufferCoords>::from((rect.size.w as f64, rect.size.h as f64)),
        );
        let damage = [Rectangle::from_size(rect.size)];

        if group.floating
            && !group.menu
            && let Some(programs) = &prepared.programs
        {
            let pad = (10.0 * scale.x).round().max(1.0) as f32;
            let expanded = Rectangle::new(
                Point::<i32, Physical>::from((rect.loc.x - pad as i32, rect.loc.y - pad as i32)),
                Size::from((rect.size.w + pad as i32 * 2, rect.size.h + pad as i32 * 2)),
            );
            let dest_size = Size::<i32, BufferCoords>::from((expanded.size.w, expanded.size.h));
            let shader_src = Rectangle::from_size(dest_size.to_f64());
            frame.render_pixel_shader_to(
                &programs.shadow,
                shader_src,
                expanded,
                dest_size,
                Some(&[Rectangle::from_size(expanded.size)]),
                group.fade,
                &[
                    Uniform::new("pad", UniformValue::_1f(pad)),
                    Uniform::new("radius", UniformValue::_1f(radius)),
                ],
            )?;
        }

        // Behind translucent window content show the blurred background,
        // clipped to the rounded window shape. Outside windows the sharp
        // background stays visible.
        if !group.menu
            && let (Some(programs), Some(blurred)) = (&prepared.programs, &prepared.blurred)
        {
            frame.render_texture_from_to(
                blurred,
                src,
                rect,
                &damage,
                &[],
                Transform::Normal,
                group.fade,
                Some(&programs.backdrop_mask),
                &mask_uniforms(blurred, rect, radius),
            )?;
        }

        let programs = prepared.programs.as_ref();
        with_corners(frame, programs, rect, radius, size, |frame| {
            draw_group(frame, group, scale)
        })?;

        if group.dim > 0.0 {
            let shade = Color32F::new(0.0, 0.0, 0.0, group.dim);
            match programs {
                Some(programs) => {
                    let filled = f32::MAX.sqrt();
                    draw_frame(frame, programs, rect, (radius, filled), (shade, group.fade))?;
                }
                None => Frame::draw_solid(frame, rect, &damage, shade * group.fade)?,
            }
        }

        // The next best thing for plain colours: the background over their corners.
        if radius > 0.0
            && group.has_solid()
            && has_background
            && let (Some(programs), Some(background)) = (&prepared.programs, &prepared.background)
        {
            frame.render_texture_from_to(
                background,
                src,
                rect,
                &damage,
                &[],
                Transform::Normal,
                group.fade,
                Some(&programs.corner_mask),
                &mask_uniforms(background, rect, radius),
            )?;
        }

        if border_width > 0.0
            && let Some(programs) = &prepared.programs
        {
            let dest_size = Size::<i32, BufferCoords>::from((rect.size.w, rect.size.h));
            let shader_src = Rectangle::from_size(dest_size.to_f64());
            let c = group.border_color;
            frame.render_pixel_shader_to(
                &programs.border,
                shader_src,
                rect,
                dest_size,
                Some(&damage),
                group.fade,
                &[
                    Uniform::new("radius", UniformValue::_1f(radius)),
                    Uniform::new("border_width", UniformValue::_1f(border_width)),
                    Uniform::new("color", UniformValue::_4f(c.r(), c.g(), c.b(), c.a())),
                ],
            )?;
        }
    }

    draw_overlay(
        frame,
        &prepared.scene,
        prepared.background.as_ref(),
        prepared.programs.as_ref(),
        scale,
    )
}

/// Sends frame callbacks and clears per-window dirty flags after a frame was
/// presented.
pub fn finish_frame(state: &mut Sora, start: Instant) {
    let active = state.active_workspace;
    let anim_prev = state.ws_anim.as_ref().map(|a| a.prev);
    let in_scene = |ws: usize| ws == active || anim_prev == Some(ws);
    let time = start.elapsed().as_millis() as u32;
    let overview = state.overview.is_some();
    let previewed = (state.switcher.as_ref()).map_or(Vec::new(), |s| s.windows.clone());
    for entry in state.windows.iter_mut().filter(|e| {
        overview || in_scene(e.workspace) && !e.minimized && !e.utility || previewed.contains(&e.id)
    }) {
        if let Some(surface) = entry.window.wl_surface() {
            send_frames(&surface, time);
        }
        entry.dirty = false;
    }
    if overview {
        // It took the news of their windows away from the other screens.
        state.share_damage();
    }
    let output = state.output.clone();
    for layer in layer_map_for_output(&output).layers() {
        send_frames(layer.layer_surface().wl_surface(), time);
    }
    state.pointer_damage = false;
    for lock in &state.lock_surfaces {
        send_frames(lock.wl_surface(), time);
    }
    state.full_damage = false;
}

/// Draws the current one of several nested screens for itself, like a display would
/// have it. False: nothing new.
fn draw_nested(
    state: &mut Sora,
    renderer: &mut GlesRenderer,
    scale: Scale<f64>,
    start: Instant,
    render_debug: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(size) = state.output.current_mode().map(|mode| mode.size) else {
        return Ok(false);
    };
    let Some(mut prepared) = prepare_scene(state, renderer, size, scale, render_debug, false)
    else {
        return Ok(false);
    };
    crate::screencopy::capture_pending(state, renderer, &prepared, size, scale);
    warm_scene(state, renderer, &mut prepared, scale);
    let kept = state
        .render_resources
        .as_mut()
        .and_then(|r| r.nested.take());
    let mut picture = match kept.filter(|(old, _)| *old == size) {
        Some((_, picture)) => picture,
        None => renderer.create_buffer(Fourcc::Argb8888, (size.w, size.h).into())?,
    };
    {
        let mut target = renderer.bind(&mut picture)?;
        let mut frame = renderer.render(&mut target, size, Transform::Flipped180)?;
        draw_final(&mut frame, &prepared, scale)?;
        let _ = frame.finish()?;
    }
    if let Some(resources) = &mut state.render_resources {
        resources.nested = Some((size, picture));
    }
    finish_frame(state, start);
    Ok(true)
}

/// Winit frame path: prepare the scene, satisfy screencopy requests and
/// composite the final frame.
pub fn render_frame(
    state: &mut Sora,
    backend: &mut WinitGraphicsBackend<GlesRenderer>,
    start: Instant,
    render_debug: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let scale = Scale::from(output_scale(state));
    let size = backend.window_size();
    if state.screen_off() {
        // Nothing to switch off in a window: it shows a black picture.
        if std::mem::take(&mut state.full_damage) {
            let (renderer, mut framebuffer) = backend.bind()?;
            let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
            frame.clear(Color32F::BLACK, &[Rectangle::from_size(size)])?;
            let _ = frame.finish()?;
            drop(framebuffer);
            backend.submit(Some(&[Rectangle::from_size(size)]))?;
        }
        return Ok(false);
    }
    if !state.screens.is_empty() {
        let mut drawn = false;
        {
            let (renderer, mut framebuffer) = backend.bind()?;
            let mut failed = None;
            state.each_screen(|state| {
                match draw_nested(state, renderer, scale, start, render_debug) {
                    Ok(new) => drawn |= new,
                    Err(err) => failed = Some(err),
                }
            });
            if let Some(err) = failed {
                return Err(err);
            }
            if !drawn {
                return Ok(false);
            }
            let mut left = 0;
            for output in state.left_to_right() {
                state.on_output(&output, |state| {
                    let resources = state.render_resources.as_mut();
                    let Some((size, picture)) = resources.and_then(|r| r.nested.as_mut()) else {
                        return Ok(());
                    };
                    let from = renderer.bind(picture)?;
                    let whole = Rectangle::from_size(*size);
                    let place = Rectangle::new((left, 0).into(), *size);
                    left += size.w;
                    renderer.blit(
                        &from,
                        &mut framebuffer,
                        whole,
                        place,
                        TextureFilter::Nearest,
                    )
                });
            }
        }
        backend.submit(Some(&[Rectangle::from_size(size)]))?;
        return Ok(true);
    }
    {
        let (renderer, mut framebuffer) = backend.bind()?;
        let Some(mut prepared) = prepare_scene(state, renderer, size, scale, render_debug, false)
        else {
            return Ok(false);
        };
        crate::screencopy::capture_pending(state, renderer, &prepared, size, scale);
        warm_scene(state, renderer, &mut prepared, scale);
        let mut frame = renderer.render(&mut framebuffer, size, Transform::Flipped180)?;
        draw_final(&mut frame, &prepared, scale)?;
        let _ = frame.finish()?;
    }
    finish_frame(state, start);
    backend.submit(Some(&[Rectangle::from_size(size)]))?;
    Ok(true)
}

/// Background clear color for the output.
pub fn clear_color(state: &Sora) -> Color32F {
    if state.locker_lost() {
        // Tells a dead locker apart from a hung compositor.
        return Color32F::new(0.25, 0.0, 0.0, 1.0);
    }
    color(state.config.decoration.background)
}

/// Effective output scale from the current wl_output state.
pub fn output_scale(state: &Sora) -> f64 {
    state.output.current_scale().fractional_scale()
}

/// Refresh rate in millihertz of a nested output: the monitor rule, else what
/// the parent compositor's monitor does, else 60 Hz.
pub fn output_refresh_mhz(state: &Sora, parent: Option<i32>) -> i32 {
    state
        .config
        .monitor_for(&state.output.name())
        .and_then(|monitor| monitor.refresh)
        .map(|hz| (hz * 1000.0).round() as i32)
        .or(parent)
        .unwrap_or(60_000)
}

#[cfg(test)]
mod tests {
    //! Pixel tests on a surfaceless EGL context. They never open a window;
    //! machines without a usable EGL device skip them.
    use super::*;
    use smithay::backend::{
        egl::{EGLContext, EGLDevice, EGLDisplay},
        renderer::ExportMem,
    };

    const SIZE: (i32, i32) = (300, 200);
    const BLUE: Color32F = Color32F::new(0.0, 0.0, 1.0, 1.0);
    const RED: Color32F = Color32F::new(1.0, 0.0, 0.0, 1.0);

    fn test_renderer() -> Option<GlesRenderer> {
        for device in EGLDevice::enumerate().ok()? {
            // SAFETY: every test uses its own display/context on one thread.
            let renderer = unsafe {
                EGLDisplay::new(device)
                    .and_then(|display| EGLContext::new(&display))
                    .ok()
                    .and_then(|context| GlesRenderer::new(context).ok())
            };
            if renderer.is_some() {
                return renderer;
            }
        }
        eprintln!("no usable EGL device, skipping pixel test");
        None
    }

    /// Composites one red 100x80 window at (60, 40) over a blue background.
    fn composite(renderer: &mut GlesRenderer, floating: bool, radius: f32) -> Vec<u8> {
        composite_with(renderer, floating, radius, |_| {})
    }

    fn composite_with(
        renderer: &mut GlesRenderer,
        floating: bool,
        radius: f32,
        change: impl FnOnce(&mut WindowGroup),
    ) -> Vec<u8> {
        let size = Size::<i32, Physical>::from(SIZE);
        let scale = Scale::from(1.0);
        let rect = Rectangle::new((60, 40).into(), (100, 80).into());
        let window = SolidColorRenderElement::new(
            Id::new(),
            rect,
            CommitCounter::default(),
            RED,
            Kind::Unspecified,
        );
        let mut scene = Scene {
            background: Vec::new(),
            windows: vec![WindowGroup {
                rect,
                elements: vec![SoraRenderElement::Solid(window)],
                floating,
                border_color: RED,
                fade: 1.0,
                map: Affine::IDENTITY,
                clip: false,
                dim: 0.0,
                bare: false,
                menu: false,
            }],
            overlay: Vec::new(),
            in_front: 0,
            switcher: None,
            overview: None,
            clear_color: BLUE,
            border_width: 4.0,
            border_radius: radius,
        };
        change(&mut scene.windows[0]);
        let programs = compile_programs(renderer).expect("shaders compile");
        let mut cache = BackdropCache::new(renderer, size).unwrap();
        cache.update_base(renderer, &scene, scale).unwrap();
        let background = cache.base;
        let prepared = PreparedScene {
            warm: None,
            part: None,
            scene,
            background: Some(background),
            blurred: None,
            programs: Some(programs),
            size,
        };
        let buffer_size = Size::<i32, BufferCoords>::from(SIZE);
        let mut target =
            Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, buffer_size)
                .unwrap();
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let mut frame = renderer
            .render(&mut framebuffer, size, Transform::Normal)
            .unwrap();
        draw_prepared(&mut frame, &prepared, scale).unwrap();
        frame.finish().unwrap().wait().unwrap();
        let mapping = renderer
            .copy_framebuffer(
                &framebuffer,
                Rectangle::from_size(buffer_size),
                Fourcc::Abgr8888,
            )
            .unwrap();
        renderer.map_texture(&mapping).unwrap().to_vec()
    }

    fn pixel(pixels: &[u8], x: i32, y: i32) -> [u8; 3] {
        let at = ((y * SIZE.0 + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    }

    #[test]
    fn rounded_corners_follow_an_offset_window() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let pixels = composite(&mut renderer, false, 20.0);
        for (x, y) in [(61, 41), (158, 41), (61, 118), (158, 118)] {
            assert_eq!(pixel(&pixels, x, y), [0, 0, 255], "corner {x},{y}");
        }
        for (x, y) in [(110, 80), (110, 42), (110, 117), (62, 80), (157, 80)] {
            assert_eq!(pixel(&pixels, x, y), [255, 0, 0], "inside {x},{y}");
        }
    }

    #[test]
    fn a_fullscreen_window_has_neither_a_frame_nor_round_corners() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut draw = |bare| {
            composite_with(&mut renderer, false, 20.0, |window| {
                window.border_color = Color32F::new(0.0, 1.0, 0.0, 1.0);
                window.bare = bare;
            })
        };
        let framed = draw(false);
        assert_eq!(pixel(&framed, 110, 41), [0, 255, 0]);
        assert_eq!(pixel(&framed, 61, 41), [0, 0, 255]);
        let bare = draw(true);
        assert_eq!(pixel(&bare, 110, 41), [255, 0, 0]);
        assert_eq!(pixel(&bare, 61, 41), [255, 0, 0]);
    }

    #[test]
    fn a_menu_brings_its_own_frame_and_shadow() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut draw = |menu| {
            composite_with(&mut renderer, true, 20.0, |window| {
                window.border_color = Color32F::new(0.0, 1.0, 0.0, 1.0);
                window.menu = menu;
            })
        };
        // Just outside the window, where the shadow falls.
        assert_ne!(pixel(&draw(false), 110, 38), [0, 0, 255]);
        let menu = draw(true);
        assert_eq!(pixel(&menu, 110, 38), [0, 0, 255]);
        assert_eq!(pixel(&menu, 110, 41), [255, 0, 0]);
        assert_eq!(pixel(&menu, 61, 41), [255, 0, 0]);
    }

    #[test]
    fn corners_show_the_window_below_whatever_way_the_output_is_turned() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let (size, scale) = (Size::<i32, Physical>::from(SIZE), Scale::from(1.0));
        let programs = compile_programs(&mut renderer).unwrap();
        let window = |renderer: &mut GlesRenderer, color, rect: Rectangle<i32, Physical>| {
            let mut texture = offscreen_texture(renderer, rect.size).unwrap();
            let mut framebuffer = renderer.bind(&mut texture).unwrap();
            let mut frame = renderer
                .render(&mut framebuffer, rect.size, Transform::Normal)
                .unwrap();
            let all = Rectangle::from_size(rect.size);
            frame.clear(color, &[all]).unwrap();
            frame.finish().unwrap().wait().unwrap();
            drop(framebuffer);
            WindowGroup {
                rect,
                elements: vec![SoraRenderElement::Snapshot(SnapshotElement {
                    id: Id::new(),
                    src: Rectangle::from_size(texture.size().to_f64()),
                    texture,
                    geometry: rect,
                    transform: Transform::Normal,
                    alpha: 1.0,
                })],
                floating: false,
                border_color: color,
                fade: 1.0,
                map: Affine::IDENTITY,
                clip: false,
                dim: 0.0,
                bare: false,
                menu: false,
            }
        };
        let green = Color32F::new(0.0, 1.0, 0.0, 1.0);
        let below = window(&mut renderer, green, Rectangle::from_size(size));
        let above = window(
            &mut renderer,
            RED,
            Rectangle::new((60, 40).into(), (100, 60).into()),
        );
        let scene = Scene {
            background: Vec::new(),
            windows: vec![below, above],
            overlay: Vec::new(),
            in_front: 0,
            switcher: None,
            overview: None,
            clear_color: BLUE,
            border_width: 0.0,
            border_radius: 20.0,
        };
        let mut cache = BackdropCache::new(&mut renderer, size).unwrap();
        cache.update_base(&mut renderer, &scene, scale).unwrap();
        let prepared = PreparedScene {
            warm: None,
            part: None,
            scene,
            background: Some(cache.base),
            blurred: None,
            programs: Some(programs),
            size,
        };
        for transform in [
            Transform::Normal,
            Transform::_90,
            Transform::_180,
            Transform::_270,
            Transform::Flipped,
            Transform::Flipped90,
            Transform::Flipped180,
            Transform::Flipped270,
        ] {
            let turned = transform.transform_size(size);
            let mut target = offscreen_texture(&mut renderer, turned).unwrap();
            let mut framebuffer = renderer.bind(&mut target).unwrap();
            let mut frame = renderer
                .render(&mut framebuffer, turned, transform)
                .unwrap();
            draw_prepared(&mut frame, &prepared, scale).unwrap();
            frame.finish().unwrap().wait().unwrap();
            let all = Rectangle::from_size((turned.w, turned.h).into());
            let mapping = renderer
                .copy_framebuffer(&framebuffer, all, Fourcc::Abgr8888)
                .unwrap();
            let pixels = renderer.map_texture(&mapping).unwrap().to_vec();
            // Counted, so it does not matter which way the turning goes.
            let count = |color: [u8; 3]| pixels.chunks(4).filter(|p| p[..3] == color).count();
            let red = count([255, 0, 0]);
            // 100x60 without the corners of a circle of 20: 344 less, some at the edge mixed.
            assert!((5500..5670).contains(&red), "{transform:?}: {red}");
            // Blue only in the corners of the screen, four times as many as in one.
            let blue = count([0, 0, 255]);
            assert!((250..350).contains(&blue), "{transform:?}: {blue}");
        }
    }

    #[test]
    fn zoomed_and_clipped_windows_stay_inside_their_frame() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let zoomed = composite_with(&mut renderer, false, 0.0, |group| {
            group.map = Affine::scaled((0.5, 0.5), center(group.rect));
        });
        // 100x80 at (60, 40) becomes 50x40 at (85, 60).
        assert_eq!(pixel(&zoomed, 86, 61), [255, 0, 0]);
        assert_eq!(pixel(&zoomed, 133, 98), [255, 0, 0]);
        for (x, y) in [(83, 80), (137, 80), (110, 58), (110, 102)] {
            assert_eq!(pixel(&zoomed, x, y), [0, 0, 255], "outside {x},{y}");
        }
        let clipped = composite_with(&mut renderer, false, 0.0, |group| {
            group.rect.size.w = 40;
            group.clip = true;
        });
        assert_eq!(pixel(&clipped, 98, 80), [255, 0, 0]);
        assert_eq!(pixel(&clipped, 102, 80), [0, 0, 255]);
    }

    #[test]
    fn closed_window_fades_out_from_its_last_picture() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.toplevel_buffered("a", "app", 200, 200);
        for _ in 0..120 {
            server.state.step_animations(1.0 / 60.0);
        }
        let mut build = |state: &mut Sora| {
            state.full_damage = true;
            build_scene(
                state,
                &mut renderer,
                Size::from((1000, 800)),
                Scale::from(1.0),
                false,
                false,
            )
            .unwrap()
            .windows
        };
        let open = build(&mut server.state);
        assert_eq!((open.len(), open[0].fade), (1, 1.0));

        server.destroy_last_toplevel();
        server.state.prune_dead();
        assert!(server.state.windows.is_empty());
        server.state.step_animations(0.05);
        let closing = build(&mut server.state);
        assert_eq!(closing.len(), 1);
        assert_eq!(closing[0].rect, open[0].rect);
        assert_eq!(closing[0].elements.len(), 1);
        assert!(closing[0].fade > 0.0 && closing[0].fade < 1.0);
        assert!(closing[0].map.rect(open[0].rect).size.w < open[0].rect.size.w);
        // The lock screen must not show it.
        server.state.locked = true;
        assert!(build(&mut server.state).is_empty());
        server.state.locked = false;

        for _ in 0..60 {
            server.state.step_animations(1.0 / 60.0);
        }
        assert!(!server.state.animating());
        assert!(build(&mut server.state).is_empty());
    }

    #[test]
    fn inactive_windows_are_dimmed_inside_their_frame() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let pixels = composite_with(&mut renderer, false, 0.0, |group| group.dim = 0.5);
        let [r, g, b] = pixel(&pixels, 110, 80);
        assert!((120..=135).contains(&r) && g == 0 && b == 0, "{r} {g} {b}");
        assert_eq!(pixel(&pixels, 20, 80), [0, 0, 255]);
    }

    #[test]
    fn layers_slide_in_from_their_edge_and_out_again() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.state.config.animations.layer_open.enabled = true;
        server.state.config.animations.layer_close.enabled = true;
        server.layer_buffered(30, true);
        let mut top = |state: &mut Sora| {
            state.full_damage = true;
            let (size, scale) = (Size::from((1000, 800)), Scale::from(1.0));
            let scene = build_scene(state, &mut renderer, size, scale, false, false).unwrap();
            let first = scene.overlay.first();
            first.map(|element| element.geometry(scale).loc.y)
        };
        server.state.step_animations(0.0);
        assert_eq!(server.state.layer_fx.len(), 1);
        assert_eq!(top(&mut server.state), Some(800));
        server.state.step_animations(0.05);
        let y = top(&mut server.state).unwrap();
        assert!(y > 770 && y < 800, "{y}");
        for _ in 0..120 {
            server.state.step_animations(1.0 / 120.0);
        }
        assert_eq!(top(&mut server.state), Some(770));

        server.destroy_last_layer();
        server.state.step_animations(0.05);
        let y = top(&mut server.state).unwrap();
        assert!(y > 770 && y < 800, "{y}");
        // The lock screen must not show it.
        server.state.locked = true;
        assert_eq!(top(&mut server.state), None);
        server.state.step_animations(0.05);
        assert!(server.state.closing_layers.is_empty());
    }

    /// Not a check, a measurement: `cargo test --release frame_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn frame_time_at_2880x1800() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.state.config.appearance.blur_enabled = true;
        for name in ["a", "b", "c", "d"] {
            server.toplevel_buffered(name, "app", 1440, 900);
        }
        let (size, scale) = (Size::from((2880, 1800)), Scale::from(1.0));
        let mut target = offscreen_texture(&mut renderer, size).unwrap();
        let mut times = Vec::new();
        for _ in 0..300 {
            let start = Instant::now();
            server.state.full_damage = true;
            let mut prepared =
                prepare_scene(&mut server.state, &mut renderer, size, scale, false, false).unwrap();
            for group in &mut prepared.scene.windows {
                group.map = Affine::shifted(100.0, 100.0);
                group.fade = 0.9;
            }
            let mut framebuffer = renderer.bind(&mut target).unwrap();
            let mut frame = renderer
                .render(&mut framebuffer, size, Transform::Normal)
                .unwrap();
            draw_prepared(&mut frame, &prepared, scale).unwrap();
            frame.finish().unwrap().wait().unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        eprintln!("median {:.2} ms, p95 {:.2} ms", times[150], times[285]);
    }

    #[test]
    fn fullscreen_hides_the_bar() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.toplevel_buffered("a", "app", 1000, 800);
        server.layer_buffered(40, false);
        let mut overlay = |state: &mut Sora| {
            state.update_workarea();
            state.full_damage = true;
            let size = Size::from((1000, 800));
            let scale = Scale::from(1.0);
            let scene = build_scene(state, &mut renderer, size, scale, false, false).unwrap();
            (scene.overlay.len(), scene.windows[0].bare)
        };
        assert_eq!(overlay(&mut server.state), (1, false));
        server.state.toggle_fullscreen();
        assert_eq!(overlay(&mut server.state), (0, true));
        server.state.toggle_fullscreen();
        assert_eq!(overlay(&mut server.state), (1, false));
    }

    #[test]
    fn minimized_window_leaves_a_picture_and_turns_around() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.state.config.animations.minimize.enabled = true;
        server.state.config.animations.restore.enabled = true;
        server.toplevel_buffered("a", "app", 200, 200);
        let id = server.state.windows[0].id;
        for _ in 0..120 {
            server.state.step_animations(1.0 / 120.0);
        }
        let mut build = |state: &mut Sora| {
            state.full_damage = true;
            let size = Size::from((1000, 800));
            build_scene(state, &mut renderer, size, Scale::from(1.0), false, false)
                .unwrap()
                .windows
        };
        build(&mut server.state);
        let states = |minimized| crate::state::WindowStates {
            minimized,
            ..Default::default()
        };
        server.state.set_window_states(id, states(true));
        server.state.step_animations(0.03);
        let leaving = build(&mut server.state);
        assert_eq!(leaving.len(), 1);
        assert!(leaving[0].fade > 0.0 && leaving[0].fade < 1.0);

        server.state.set_window_states(id, states(false));
        assert!(server.state.closing.is_empty());
        let back = build(&mut server.state);
        assert_eq!(back.len(), 1);
        assert!((back[0].fade - leaving[0].fade).abs() < 0.01);
    }

    #[test]
    fn floating_window_casts_a_shadow() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let pixels = composite(&mut renderer, true, 0.0);
        for (x, y) in [(58, 80), (161, 80), (110, 38), (110, 121)] {
            assert!(pixel(&pixels, x, y)[2] < 235, "no shadow at {x},{y}");
        }
        assert_eq!(pixel(&pixels, 20, 80), [0, 0, 255]);
    }

    #[test]
    fn blur_does_not_wrap_around_screen_edges() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let size = Size::<i32, Physical>::from(SIZE);
        let left = SolidColorRenderElement::new(
            Id::new(),
            Rectangle::from_size((SIZE.0 / 2, SIZE.1).into()),
            CommitCounter::default(),
            RED,
            Kind::Unspecified,
        );
        let scene = Scene {
            background: vec![SoraRenderElement::Solid(left)],
            windows: Vec::new(),
            overlay: Vec::new(),
            in_front: 0,
            switcher: None,
            overview: None,
            clear_color: BLUE,
            border_width: 0.0,
            border_radius: 0.0,
        };
        let appearance = AppearanceConfig {
            blur_radius: 24,
            blur_passes: 3,
            ..AppearanceConfig::default()
        };
        let programs = compile_programs(&mut renderer).unwrap();
        let mut cache = BackdropCache::new(&mut renderer, size).unwrap();
        cache
            .update_base(&mut renderer, &scene, Scale::from(1.0))
            .unwrap();
        let mut blurred = cache
            .update_blur(&mut renderer, &appearance, &programs)
            .unwrap();
        let framebuffer = renderer.bind(&mut blurred).unwrap();
        let mapping = renderer
            .copy_framebuffer(
                &framebuffer,
                Rectangle::from_size(SIZE.into()),
                Fourcc::Abgr8888,
            )
            .unwrap();
        let pixels = renderer.map_texture(&mapping).unwrap().to_vec();
        let [r, _, b] = pixel(&pixels, 0, 100);
        assert!(
            r > 250 && b < 5,
            "right edge bled into the left: r={r} b={b}"
        );
        let [r, _, b] = pixel(&pixels, 150, 100);
        assert!(r > 60 && b > 60, "the middle must be blurred: r={r} b={b}");
    }

    #[test]
    fn locked_scene_hides_windows() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.toplevel_buffered("secret", "app", 200, 200);
        let size = Size::from((1000, 800));
        let mut windows = |state: &mut Sora| {
            state.full_damage = true;
            build_scene(state, &mut renderer, size, Scale::from(1.0), false, false)
                .unwrap()
                .windows
                .len()
        };
        assert_eq!(windows(&mut server.state), 1);
        server.state.locked = true;
        assert_eq!(windows(&mut server.state), 0);
    }

    #[test]
    fn workspace_slide_covers_one_output_width_on_hidpi() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let mut server = crate::test_support::TestServer::new();
        server.toplevel_buffered("a", "app", 200, 200);
        let state = &mut server.state;
        state.windows[0].alpha.start_at(1.0);
        // The incoming workspace starts exactly one output width away.
        state.ws_anim = Some(crate::state::WsAnim {
            held: false,
            prev: 1,
            dir: 1.0,
            spring: crate::anim::Spring::workspace(&state.config.animations.workspace),
        });
        let size = Size::from((3000, 1600));
        let scene =
            build_scene(state, &mut renderer, size, Scale::from(2.0), false, false).unwrap();
        let group = &scene.windows[0];
        assert_eq!(group.map.rect(group.rect).loc.x, 3000);
    }

    #[test]
    fn backdrop_textures_are_reused_and_refreshed() {
        let Some(mut renderer) = test_renderer() else {
            return;
        };
        let size = Size::<i32, Physical>::from(SIZE);
        let scale = Scale::from(1.0);
        let id = Id::new();
        let scene = |commit: usize, color: Color32F| Scene {
            background: vec![SoraRenderElement::Solid(SolidColorRenderElement::new(
                id.clone(),
                Rectangle::from_size(size),
                CommitCounter::from(commit),
                color,
                Kind::Unspecified,
            ))],
            windows: Vec::new(),
            overlay: Vec::new(),
            in_front: 0,
            switcher: None,
            overview: None,
            clear_color: BLUE,
            border_width: 0.0,
            border_radius: 0.0,
        };
        let programs = compile_programs(&mut renderer).unwrap();
        let mut appearance = AppearanceConfig::default();
        let mut cache = BackdropCache::new(&mut renderer, size).unwrap();
        let mut run = |cache: &mut BackdropCache, scene: &Scene, appearance: &AppearanceConfig| {
            cache.update_base(&mut renderer, scene, scale).unwrap();
            let redraw = cache.blur.as_ref().and_then(|blur| blur.radius).is_none();
            let mut blurred = cache
                .update_blur(&mut renderer, appearance, &programs)
                .unwrap();
            let texture = blurred.tex_id();
            let framebuffer = renderer.bind(&mut blurred).unwrap();
            let mapping = renderer
                .copy_framebuffer(
                    &framebuffer,
                    Rectangle::from_size(SIZE.into()),
                    Fourcc::Abgr8888,
                )
                .unwrap();
            let pixels = renderer.map_texture(&mapping).unwrap();
            (texture, redraw, pixel(pixels, 150, 100))
        };
        let (first, redraw, color) = run(&mut cache, &scene(1, RED), &appearance);
        assert!(redraw);
        assert_eq!(color, [255, 0, 0]);
        // Unchanged background: same texture, no passes.
        let (texture, redraw, _) = run(&mut cache, &scene(1, RED), &appearance);
        assert_eq!((texture, redraw), (first, false));
        // New commit: same texture, new contents.
        let green = Color32F::new(0.0, 1.0, 0.0, 1.0);
        let (texture, redraw, color) = run(&mut cache, &scene(2, green), &appearance);
        assert_eq!((texture, redraw, color), (first, true, [0, 255, 0]));
        // A different pass count needs a different chain.
        appearance.blur_passes = 1;
        run(&mut cache, &scene(2, green), &appearance);
        assert_eq!(cache.blur.as_ref().unwrap().targets.len(), 2);
    }
}
