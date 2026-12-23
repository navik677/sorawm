//! Global compositor state: window map, protocol handlers and focus management.

use std::{
    borrow::Cow,
    collections::HashMap,
    os::unix::io::OwnedFd,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::drag::{DragGrab, DragKind};
use crate::layout::{Layout, LayoutMode, Orientation, WindowId};
use smithay::{
    backend::{
        allocator::{Buffer as _, dmabuf::Dmabuf, format::FormatSet},
        drm::DrmNode,
        input::{KeyState, TouchSlot},
        renderer::{
            element::{memory::MemoryRenderBuffer, solid::SolidColorBuffer},
            utils::on_commit_buffer_handler,
        },
    },
    delegate_compositor, delegate_cursor_shape, delegate_data_control, delegate_data_device,
    delegate_dmabuf, delegate_ext_data_control, delegate_foreign_toplevel_list,
    delegate_fractional_scale, delegate_idle_inhibit, delegate_keyboard_shortcuts_inhibit,
    delegate_layer_shell, delegate_output, delegate_primary_selection, delegate_seat, delegate_shm,
    delegate_viewporter, delegate_xdg_activation, delegate_xdg_decoration, delegate_xdg_shell,
    delegate_xwayland_shell,
    desktop::{
        LayerMap, LayerSurface as DesktopLayerSurface, PopupGrab, PopupKeyboardGrab, PopupKind,
        PopupManager, PopupPointerGrab, PopupUngrabStrategy, Window, WindowSurfaceType,
        find_popup_root_surface, layer_map_for_output,
    },
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{
            KeyboardHandle, KeyboardTarget, KeysymHandle, Layout as KeyboardLayout, ModifiersState,
        },
        pointer::{
            AxisFrame, ButtonEvent, CursorImageStatus, Focus as PointerFocus,
            GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
            GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
            GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent, PointerTarget,
            RelativeMotionEvent,
        },
    },
    output::Output,
    reexports::{
        wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode,
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            Client, Resource,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer, wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
        },
    },
    utils::{Clock, IsAlive, Logical, Monotonic, Point, Rectangle, Serial, Size},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes,
            TraversalAction, add_pre_commit_hook, with_states, with_surface_tree_downward,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        foreign_toplevel_list::{
            ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState,
        },
        fractional_scale::{self, FractionalScaleHandler, FractionalScaleManagerState},
        idle_inhibit::IdleInhibitHandler,
        keyboard_shortcuts_inhibit::{
            KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState,
            KeyboardShortcutsInhibitor, KeyboardShortcutsInhibitorSeat,
        },
        seat::WaylandFocus,
        selection::{
            SelectionHandler, SelectionSource, SelectionTarget,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
                set_data_device_focus,
            },
            ext_data_control,
            primary_selection::{
                PrimarySelectionHandler, PrimarySelectionState, set_primary_focus,
            },
            wlr_data_control,
        },
        session_lock::{LockSurface, SessionLockManagerState},
        shell::{
            wlr_layer::{
                KeyboardInteractivity, Layer as WlrLayer, LayerSurface as WlrLayerSurface,
                LayerSurfaceCachedState, LayerSurfaceData, WlrLayerShellHandler,
                WlrLayerShellState,
            },
            xdg::{
                PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
                XdgToplevelSurfaceData,
                decoration::{XdgDecorationHandler, XdgDecorationState},
            },
        },
        shm::{ShmHandler, ShmState},
        viewporter::ViewporterState,
        xdg_activation::{
            XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData,
        },
        xwayland_shell::XWaylandShellState,
    },
    xwayland::X11Surface,
};

/// Keyboard focus target: a regular Wayland surface (toplevel, layer, lock,
/// popup) or an XWayland window (which additionally updates X11 input focus).
#[derive(Debug, Clone)]
pub enum FocusTarget {
    Surface(WlSurface),
    X11(X11Surface),
}

impl PartialEq for FocusTarget {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Surface(a), Self::Surface(b)) => a == b,
            (Self::X11(a), Self::X11(b)) => a == b,
            _ => false,
        }
    }
}

impl IsAlive for FocusTarget {
    fn alive(&self) -> bool {
        match self {
            Self::Surface(surface) => surface.alive(),
            Self::X11(surface) => surface.alive(),
        }
    }
}

impl WaylandFocus for FocusTarget {
    fn wl_surface(&self) -> Option<Cow<'_, WlSurface>> {
        match self {
            Self::Surface(surface) => Some(Cow::Borrowed(surface)),
            Self::X11(surface) => surface.wl_surface().map(Cow::Owned),
        }
    }
}

impl From<smithay::desktop::PopupKind> for FocusTarget {
    fn from(kind: smithay::desktop::PopupKind) -> Self {
        Self::Surface(WlSurface::from(kind))
    }
}

/// Pointer focus target matching [`FocusTarget`]; popup grabs require the
/// pointer focus type to be constructible from the keyboard focus type.
#[derive(Debug, Clone)]
pub enum PointerTargetFocus {
    Surface(WlSurface),
    X11(X11Surface),
}

impl PartialEq for PointerTargetFocus {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Surface(a), Self::Surface(b)) => a == b,
            (Self::X11(a), Self::X11(b)) => a == b,
            _ => false,
        }
    }
}

impl IsAlive for PointerTargetFocus {
    fn alive(&self) -> bool {
        match self {
            Self::Surface(surface) => surface.alive(),
            Self::X11(surface) => surface.alive(),
        }
    }
}

impl WaylandFocus for PointerTargetFocus {
    fn wl_surface(&self) -> Option<Cow<'_, WlSurface>> {
        match self {
            Self::Surface(surface) => Some(Cow::Borrowed(surface)),
            Self::X11(surface) => surface.wl_surface().map(Cow::Owned),
        }
    }
}

impl From<FocusTarget> for PointerTargetFocus {
    fn from(target: FocusTarget) -> Self {
        match target {
            FocusTarget::Surface(surface) => Self::Surface(surface),
            FocusTarget::X11(surface) => Self::X11(surface),
        }
    }
}

impl PointerTarget<Sora> for PointerTargetFocus {
    fn enter(&self, seat: &Seat<Sora>, data: &mut Sora, event: &MotionEvent) {
        match self {
            Self::Surface(s) => PointerTarget::enter(s, seat, data, event),
            Self::X11(s) => PointerTarget::enter(s, seat, data, event),
        }
    }
    fn motion(&self, seat: &Seat<Sora>, data: &mut Sora, event: &MotionEvent) {
        match self {
            Self::Surface(s) => PointerTarget::motion(s, seat, data, event),
            Self::X11(s) => PointerTarget::motion(s, seat, data, event),
        }
    }
    fn relative_motion(&self, seat: &Seat<Sora>, data: &mut Sora, event: &RelativeMotionEvent) {
        match self {
            Self::Surface(s) => PointerTarget::relative_motion(s, seat, data, event),
            Self::X11(s) => PointerTarget::relative_motion(s, seat, data, event),
        }
    }
    fn button(&self, seat: &Seat<Sora>, data: &mut Sora, event: &ButtonEvent) {
        match self {
            Self::Surface(s) => PointerTarget::button(s, seat, data, event),
            Self::X11(s) => PointerTarget::button(s, seat, data, event),
        }
    }
    fn axis(&self, seat: &Seat<Sora>, data: &mut Sora, frame: AxisFrame) {
        match self {
            Self::Surface(s) => PointerTarget::axis(s, seat, data, frame),
            Self::X11(s) => PointerTarget::axis(s, seat, data, frame),
        }
    }
    fn frame(&self, seat: &Seat<Sora>, data: &mut Sora) {
        match self {
            Self::Surface(s) => PointerTarget::frame(s, seat, data),
            Self::X11(s) => PointerTarget::frame(s, seat, data),
        }
    }
    fn gesture_swipe_begin(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        event: &GestureSwipeBeginEvent,
    ) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_swipe_begin(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_swipe_begin(s, seat, data, event),
        }
    }
    fn gesture_swipe_update(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        event: &GestureSwipeUpdateEvent,
    ) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_swipe_update(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_swipe_update(s, seat, data, event),
        }
    }
    fn gesture_swipe_end(&self, seat: &Seat<Sora>, data: &mut Sora, event: &GestureSwipeEndEvent) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_swipe_end(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_swipe_end(s, seat, data, event),
        }
    }
    fn gesture_pinch_begin(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        event: &GesturePinchBeginEvent,
    ) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_pinch_begin(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_pinch_begin(s, seat, data, event),
        }
    }
    fn gesture_pinch_update(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        event: &GesturePinchUpdateEvent,
    ) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_pinch_update(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_pinch_update(s, seat, data, event),
        }
    }
    fn gesture_pinch_end(&self, seat: &Seat<Sora>, data: &mut Sora, event: &GesturePinchEndEvent) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_pinch_end(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_pinch_end(s, seat, data, event),
        }
    }
    fn gesture_hold_begin(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        event: &GestureHoldBeginEvent,
    ) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_hold_begin(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_hold_begin(s, seat, data, event),
        }
    }
    fn gesture_hold_end(&self, seat: &Seat<Sora>, data: &mut Sora, event: &GestureHoldEndEvent) {
        match self {
            Self::Surface(s) => PointerTarget::gesture_hold_end(s, seat, data, event),
            Self::X11(s) => PointerTarget::gesture_hold_end(s, seat, data, event),
        }
    }
    fn leave(&self, seat: &Seat<Sora>, data: &mut Sora, serial: Serial, time: u32) {
        match self {
            Self::Surface(s) => PointerTarget::leave(s, seat, data, serial, time),
            Self::X11(s) => PointerTarget::leave(s, seat, data, serial, time),
        }
    }
}

impl KeyboardTarget<Sora> for FocusTarget {
    fn enter(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        keys: Vec<KeysymHandle<'_>>,
        serial: Serial,
    ) {
        match self {
            Self::Surface(surface) => KeyboardTarget::enter(surface, seat, data, keys, serial),
            Self::X11(surface) => KeyboardTarget::enter(surface, seat, data, keys, serial),
        }
    }

    fn leave(&self, seat: &Seat<Sora>, data: &mut Sora, serial: Serial) {
        match self {
            Self::Surface(surface) => KeyboardTarget::leave(surface, seat, data, serial),
            Self::X11(surface) => KeyboardTarget::leave(surface, seat, data, serial),
        }
    }

    fn key(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        key: KeysymHandle<'_>,
        state: KeyState,
        serial: Serial,
        time: u32,
    ) {
        match self {
            Self::Surface(surface) => {
                KeyboardTarget::key(surface, seat, data, key, state, serial, time)
            }
            Self::X11(surface) => {
                KeyboardTarget::key(surface, seat, data, key, state, serial, time)
            }
        }
    }

    fn modifiers(
        &self,
        seat: &Seat<Sora>,
        data: &mut Sora,
        modifiers: ModifiersState,
        serial: Serial,
    ) {
        match self {
            Self::Surface(surface) => {
                KeyboardTarget::modifiers(surface, seat, data, modifiers, serial)
            }
            Self::X11(surface) => KeyboardTarget::modifiers(surface, seat, data, modifiers, serial),
        }
    }
}

/// A mapped toplevel with compositor-controlled placement.
pub struct WindowEntry {
    /// Stable id used by the layout engine.
    pub id: WindowId,
    /// How far the window has appeared, 0 to 1.
    pub alpha: crate::anim::Spring,
    pub fx: crate::anim::WindowFx,
    /// Motion towards `rect`; read it through `motion()`.
    pub motion: Option<crate::anim::RectMotion>,
    /// The client hears of its new, smaller size when the motion ends.
    pub late_configure: bool,
    /// What the window looked like in the last frame. Its surfaces are gone
    /// by the time it closes.
    pub snapshot: Option<crate::render::WindowSnapshot>,
    /// Current xdg toplevel title (tracked via `title_changed`).
    pub title: String,
    /// Current xdg toplevel app id (tracked via `app_id_changed`).
    pub app_id: String,
    /// Foreign-toplevel-management handle, kept for shells' taskbars.
    pub foreign: smithay::wayland::foreign_toplevel_list::ForeignToplevelHandle,
    /// zwlr-foreign-toplevel handle for wlroots-style taskbar clients.
    pub zwlr: crate::zwlr_toplevel::ZwlrHandle,
    pub window: Window,
    pub loc: Point<i32, Logical>,
    /// Last tile rect assigned by the layout.
    pub rect: Rectangle<i32, Logical>,
    pub workspace: usize,
    /// True when the window bypasses the tiling layout.
    pub floating: bool,
    /// Follows to every workspace, as long as it floats.
    pub pinned: bool,
    /// Client-requested maximized state (fills the tiling zone).
    pub maximized: bool,
    /// Client-requested fullscreen state (fills the whole output).
    pub fullscreen: bool,
    /// Client-requested minimized state (window is not rendered or hit).
    pub minimized: bool,
    /// Helper surface (wl-clipboard & friends): maps a 1×1 window that
    /// would steal a dwindle slot; evicted from tiling/render/focus.
    pub utility: bool,
    /// Window opacity from `[[window_rule]]` (1.0 = fully opaque).
    pub opacity: f32,
    /// Map time, used for the utility-eviction grace period.
    pub born: std::time::Instant,
    /// Window rules are applied on the first commit, once the client has
    /// sent its title/app_id.
    pub rules_applied: bool,
    /// Floating geometry saved while a floating window is maximized or
    /// fullscreen, restored when it leaves that state.
    pub restore_rect: Option<Rectangle<i32, Logical>>,
    /// X11 override-redirect surface (menus, tooltips): positioned by the
    /// X client, never tiled or focused.
    pub override_redirect: bool,
    /// Member of the special workspace; the value remembers whether the
    /// window floated before. Hidden special windows are minimized.
    pub special: Option<bool>,
    /// Pseudotiled: wanted size inside the tile.
    pub pseudo: Option<Size<i32, Logical>>,
    pub dirty: bool,
}

impl WindowEntry {
    /// The part of the surface that counts as the window.
    pub fn geometry(&self) -> Rectangle<i32, Logical> {
        let mut geometry = self.window.geometry();
        // What smithay says about new menus is wrong, see `created_geometry`.
        if self.override_redirect && !geometry.is_empty() {
            geometry.size = self.rect.size;
        }
        geometry
    }

    /// Stays on the screen when the workspace changes.
    pub fn stays(&self) -> bool {
        self.pinned && self.floating && !self.fullscreen && self.special.is_none()
    }
}

/// Client/compositor-requested xdg toplevel states.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowStates {
    pub maximized: bool,
    pub fullscreen: bool,
    pub minimized: bool,
}

/// Workspace switch: while `spring` runs 0→1 the previous workspace leaves
/// and the incoming one arrives (see `effects::workspace_pose`).
pub struct WsAnim {
    pub prev: usize,
    /// +1 when moving to a higher index (incoming enters from the right).
    pub dir: f64,
    pub spring: crate::anim::Spring,
    /// Fingers on the touchpad hold it where it is.
    pub held: bool,
}

/// Locks it even if somebody panicked while holding it: a compositor goes on.
pub fn locked<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Global compositor state.
pub struct Sora {
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub layer_shell: WlrLayerShellState,
    pub foreign_toplevel: ForeignToplevelListState,
    /// zwlr-foreign-toplevel-manager state for wlroots-style taskbar clients.
    pub zwlr_toplevel: crate::zwlr_toplevel::ZwlrToplevelState,
    /// Surfaces currently holding an idle inhibitor (dead ones pruned on read).
    pub idle_inhibitors: Vec<WlSurface>,
    pub session_lock: SessionLockManagerState,
    /// ext-session-lock surfaces, one per locked output (empty when unlocked).
    pub lock_surfaces: Vec<LockSurface>,
    /// True while a session lock is active.
    pub locked: bool,
    /// Who holds the session lock (see `session_lock.rs`).
    pub lock_control: crate::session_lock::LockControl,
    /// True for the winit backend (sora inside another compositor).
    pub nested: bool,
    /// Modifiers held through keys xkb currently treats as layout switches.
    pub group_mods: u8,
    /// Held bind with `repeat = true`: keycode and next firing time.
    pub key_repeat: Option<(u32, std::time::Instant)>,
    /// Last scroll-wheel bind, to turn a burst of scroll events into one step.
    pub last_wheel_bind: Option<std::time::Instant>,
    /// Window to refocus when the special workspace is hidden.
    pub special_return: Option<WindowId>,
    /// VT switch requested with ctrl+alt+Fn, executed by the DRM backend.
    pub pending_vt: Option<i32>,
    pub shm_state: ShmState,
    /// Linux dmabuf protocol state/global (GPU client buffers).
    pub dmabuf_state: DmabufState,
    pub dmabuf_global: Option<DmabufGlobal>,
    pub dmabuf_node: Option<DrmNode>,
    /// Formats the active renderer can import via linux-dmabuf.
    pub dmabuf_formats: Option<FormatSet>,
    /// Persistent solid-color buffers so damage tracking sees stable ids.
    pub solid_cache: HashMap<(WindowId, u8), SolidColorBuffer>,
    /// Client-requested pointer cursor (named theme icon or surface).
    pub cursor_status: CursorImageStatus,
    /// Cache of loaded named cursor icons: buffer + hotspot (x, y).
    pub cursor_cache: HashMap<String, (MemoryRenderBuffer, i32, i32)>,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    /// Display handle used for selection focus updates.
    pub display_handle: smithay::reexports::wayland_server::DisplayHandle,
    /// Primary selection (middle-click paste).
    pub primary_selection_state: PrimarySelectionState,
    /// wlr-data-control / ext-data-control clipboard managers.
    pub wlr_data_control_state: wlr_data_control::DataControlState,
    pub ext_data_control_state: ext_data_control::DataControlState,
    /// xdg-activation-v1 focus-stealing tokens.
    pub xdg_activation_state: XdgActivationState,
    /// wp-fractional-scale-v1 + wp-viewporter (kept alive to keep globals
    /// registered; the protocol handlers dispatch through them).
    #[allow(dead_code)]
    pub fractional_scale_state: FractionalScaleManagerState,
    #[allow(dead_code)]
    pub viewporter_state: ViewporterState,
    /// wlr-screencopy-v1 pending capture queue.
    pub screencopy: crate::screencopy::ScreencopyState,
    /// ext-idle-notify-v1 notifications.
    pub idle: crate::idle::Idle,
    /// `gamemode on`, see `App::set_game_mode`.
    pub game_mode: bool,
    pub night: crate::night::Night,
    pub idle_notify: crate::idle_notify::IdleNotifyState,
    /// wp-cursor-shape-v1 global (kept alive for dispatch).
    #[allow(dead_code)]
    pub cursor_shape_state: smithay::wayland::cursor_shape::CursorShapeManagerState,
    /// xwayland-shell-v1 global (XWayland window association).
    pub xwayland_shell_state: XWaylandShellState,
    /// X11 window manager once XWayland is ready.
    pub xwm: Option<smithay::xwayland::X11Wm>,
    /// Calloop handle for XWM selection transfers.
    pub xwm_handle: Option<calloop::LoopHandle<'static, crate::app::App>>,
    /// The Xwayland server's Wayland connection (its scale follows the output).
    pub xwayland_client: Option<Client>,
    /// XWayland display number (`DISPLAY=:N`).
    pub x_display: Option<u32>,
    /// Cached GLES shader programs for the eye-candy renderer.
    pub render_resources: Option<crate::render::RenderResources>,
    /// Set after the first background/blur fallback warning (log once).
    pub render_fallback_logged: bool,
    /// Server-side xdg-decoration global (forces `Mode::ServerSide`).
    #[allow(dead_code)]
    pub xdg_decoration_state: XdgDecorationState,
    /// Kept for dispatch commands and grabs (M2+).
    #[allow(dead_code)]
    pub seat: Seat<Self>,
    pub keyboard: KeyboardHandle<Self>,
    /// Mapped windows, back to front in z-order.
    pub windows: Vec<WindowEntry>,
    /// Dwindle layouts, one per workspace.
    pub layouts: Vec<Layout>,
    /// Index of the workspace currently displayed.
    pub active_workspace: usize,
    /// Focused window of the active workspace (source of truth for keybinds).
    pub focused: Option<WindowId>,
    /// Last focused window per workspace, for restore on switch.
    pub workspace_focus: Vec<Option<WindowId>>,
    /// Counter handing out stable window ids.
    pub next_window_id: WindowId,
    /// Set when tile geometry must be recomputed and re-sent to clients.
    pub layout_dirty: bool,
    /// Tiles keep their places until a new window has something to show.
    pub layout_held: bool,
    pub shortcuts_inhibit: KeyboardShortcutsInhibitState,
    /// Bitmask of held modifiers (see `config::MOD_*`).
    pub held_mods: u8,
    /// Active user configuration (keybinds, workspace count).
    pub config: crate::config::Config,
    /// sora's Wayland socket name; spawned children are pointed at it.
    pub wayland_display: String,
    /// Set by the `exit` action; the main loop quits on it.
    pub should_exit: bool,
    /// Logical size of the nested output, for IPC-driven geometry.
    pub output_size: Size<i32, Logical>,
    /// The other screens; see `screens.rs`.
    pub screens: Vec<crate::screens::Screen>,
    /// The pointer moved: only its own screen has to be drawn.
    pub pointer_damage: bool,
    /// What clients know each screen by.
    pub output_globals: Vec<(
        Output,
        smithay::reexports::wayland_server::backend::GlobalId,
    )>,
    /// The single nested output; layer-shell surfaces are mapped onto it.
    pub output: Output,
    pub popup_manager: PopupManager,
    /// Last pointer position in compositor-logical space.
    pub pointer_pos: Point<f64, Logical>,
    /// Not drawn after a touch, until the mouse moves again.
    pub pointer_hidden: bool,
    /// Fingers on the screen, where they were last.
    pub touch_points: HashMap<TouchSlot, Point<f64, Logical>>,
    /// The finger that uses the overview, and where it is.
    pub overview_touch: Option<(smithay::backend::input::TouchSlot, Point<f64, Logical>)>,
    /// The open window switcher.
    pub switcher: Option<crate::switcher::Switcher>,
    /// What the fingers on the touchpad are doing.
    pub gesture: Option<crate::gestures::Gesture>,
    /// The open overview.
    pub overview: Option<crate::overview::Overview>,
    /// How much the current screen is magnified; see `zoom.rs`.
    pub zoom: Option<crate::anim::Spring>,
    /// Windows in the order they last had the focus, the latest at the end.
    pub focus_history: Vec<WindowId>,
    /// Number of touch screens plugged in.
    pub touch_screens: usize,
    /// What the pointer was last pointed at, see `refresh_pointer_focus`.
    pub last_pointer_focus: Option<(WlSurface, Point<f64, Logical>)>,
    /// Tiling zone applied on the last layout pass; layer-surface commits
    /// compare against it to notice bar restyles (height/position changes).
    pub last_tiling_zone: Option<Rectangle<i32, Logical>>,
    /// Window being moved or resized with the pointer, if any.
    pub drag: Option<DragGrab>,
    /// Held buttons whose press was not passed to clients; their release
    /// must not be either.
    pub swallowed_buttons: Vec<u32>,
    /// Active xdg_popup seat grab (pointer + keyboard), if any.
    pub popup_grab: Option<PopupGrab<Self>>,
    /// Active Hyprland-style workspace-switch carousel, if any.
    pub ws_anim: Option<WsAnim>,
    /// Closed windows that are still fading out.
    pub closing: Vec<crate::anim::ClosingWindow>,
    /// Visibility of the mapped top/overlay layer surfaces.
    pub layer_fx: Vec<crate::anim::LayerFx>,
    pub closing_layers: Vec<crate::anim::ClosingLayer>,
    /// Active keyboard layout and Caps Lock as reported over IPC.
    pub keyboard_line: String,
    /// Set when the whole frame must be repainted (startup, structural changes).
    pub full_damage: bool,
    /// Monotonic serial counter for input events.
    pub serial: u32,
}

impl Sora {
    pub fn next_serial(&mut self) -> Serial {
        self.serial = self.serial.wrapping_add(1);
        Serial::from(self.serial)
    }

    /// Reads the current xdg toplevel title/app id from the (public) role
    /// data attached to the surface.
    pub fn toplevel_meta(surface: &WlSurface) -> (String, String) {
        with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .map(|data| {
                    let role = locked(data);
                    (
                        role.title.clone().unwrap_or_default(),
                        role.app_id.clone().unwrap_or_default(),
                    )
                })
                .unwrap_or_default()
        })
    }

    /// Records user input for idle-notify clients (resumes idle state).
    pub fn mark_activity(&mut self) {
        self.idle_notify.activity();
        self.idle_activity();
    }

    /// Advances idle notification timers; called from the compositor tick.
    pub fn tick_idle_notify(&mut self) {
        let inhibited = !self.idle_inhibitors.is_empty();
        self.idle_notify.tick(inhibited);
        self.tick_idle(inhibited);
    }

    /// Updates clipboard/primary-selection focus to the current keyboard
    /// focus client (also called when focus is cleared).
    fn sync_selection_focus(&self) {
        let client = self
            .keyboard
            .current_focus()
            .and_then(|target| target.wl_surface().and_then(|surface| surface.client()));
        set_data_device_focus(&self.display_handle, &self.seat, client.clone());
        set_primary_focus(&self.display_handle, &self.seat, client);
    }

    /// Refreshes `keyboard_line` after key events and keymap changes.
    pub fn update_keyboard_line(&mut self) {
        let keyboard = self.keyboard.clone();
        let caps = keyboard.modifier_state().caps_lock;
        let (index, name) = keyboard.with_xkb_state(self, |context| {
            let xkb = locked(context.xkb());
            let layout = xkb.active_layout();
            (layout.0 as usize, xkb.layout_name(layout).to_string())
        });
        let code = self.config.input.keyboard.layout.split(',').nth(index);
        let code = code.map(str::trim).filter(|code| !code.is_empty());
        self.keyboard_line = format!(
            "keyboard layout={} index={index} caps={} name={name}",
            code.unwrap_or("us"),
            if caps { "on" } else { "off" },
        );
    }

    /// Activates the next configured keyboard layout.
    pub fn next_keyboard_layout(&mut self) {
        let keyboard = self.keyboard.clone();
        keyboard.with_xkb_state(self, |mut context| context.cycle_next_layout());
        self.update_keyboard_line();
    }

    /// Activates `layout` if the keymap has it and returns the previous one.
    pub fn set_keyboard_layout(&mut self, layout: KeyboardLayout) -> KeyboardLayout {
        let keyboard = self.keyboard.clone();
        let previous = keyboard.with_xkb_state(self, |mut context| {
            let (previous, known) = {
                let xkb = locked(context.xkb());
                (xkb.active_layout(), xkb.layouts().any(|l| l == layout))
            };
            if known && previous != layout {
                context.set_layout(layout);
            }
            previous
        });
        self.update_keyboard_line();
        previous
    }

    /// Drops windows whose toplevel died. Returns true if the map changed.
    pub fn prune_dead(&mut self) -> bool {
        // Inhibitor surfaces can die without an explicit destroy request.
        self.idle_inhibitors.retain(|surface| surface.is_alive());
        let before = self.windows.len();
        let mut dead: Vec<ForeignToplevelHandle> = Vec::new();
        let mut dead_zwlr: Vec<crate::zwlr_toplevel::ZwlrHandle> = Vec::new();
        for entry in self
            .windows
            .extract_if(.., |entry| !entry.window.alive())
            .collect::<Vec<_>>()
        {
            dead.push(entry.foreign.clone());
            dead_zwlr.push(entry.zwlr.clone());
            self.animate_close(entry);
        }
        for handle in dead {
            self.foreign_toplevel.remove_toplevel(&handle);
        }
        for handle in dead_zwlr {
            handle.send_closed();
            self.zwlr_toplevel.remove(&handle);
        }
        if self.windows.len() != before {
            self.prune_switcher();
            self.prune_overview();
            let live: Vec<WindowId> = self.windows.iter().map(|entry| entry.id).collect();
            self.solid_cache.retain(|(id, _), _| live.contains(id));
            for layout in &mut self.layouts {
                for id in layout.order() {
                    if !live.contains(&id) {
                        layout.remove(id);
                    }
                }
            }
            for slot in &mut self.workspace_focus {
                if slot.is_some_and(|id| !live.contains(&id)) {
                    *slot = None;
                }
            }
            let focused_died = self.focused.is_none_or(|id| !live.contains(&id));
            if focused_died {
                self.focused = None;
            }
            if focused_died && !self.locked {
                let serial = self.next_serial();
                if let Some(next_id) = self.focus_order(self.active_workspace).into_iter().next() {
                    if let Some(index) = self.windows.iter().position(|entry| entry.id == next_id) {
                        self.focus_window(index, serial);
                    }
                } else {
                    self.clear_focus(serial);
                }
            }
            self.layout_dirty = true;
            for entry in &mut self.windows {
                entry.dirty = true;
            }
            self.full_damage = true;
            return true;
        }
        false
    }

    /// Indices of windows on the active workspace, back to front.
    pub fn active_indices(&self) -> Vec<usize> {
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.workspace == self.active_workspace)
            .map(|(index, _)| index)
            .collect()
    }

    /// Index of the topmost window receiving input at a compositor-space point.
    pub fn window_at(&self, pos: Point<f64, Logical>) -> Option<usize> {
        self.active_indices().into_iter().rev().find(|index| {
            let entry = &self.windows[*index];
            !entry.minimized
                && !entry.utility
                && entry
                    .window
                    .surface_under(entry_local(entry, pos), WindowSurfaceType::ALL)
                    .is_some()
        })
    }

    /// Surface under a compositor-space point, with the origin of that
    /// surface in compositor-logical space.
    ///
    /// Smithay's `PointerHandle::motion` expects the pointer position in
    /// global space and subtracts the returned focus origin to get
    /// surface-local coordinates.
    ///
    /// Layer surfaces (bars, launchers) are checked first: they sit above
    /// normal windows. Background/Bottom layers are technically below
    /// windows; accepting that approximation keeps input routing simple.
    pub fn pointer_focus(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        // While locked, all pointer input goes to the lock screen.
        if self.locked {
            let surface = self.lock_surfaces.first()?.wl_surface().clone();
            return Some((surface, Point::from((0.0, 0.0))));
        }
        if let Some(hit) = self.layer_surface_at(pos) {
            return Some(hit);
        }
        let entry = &self.windows[self.window_at(pos)?];
        let local = entry_local(entry, pos);
        let (surface, surface_loc) = entry.window.surface_under(local, WindowSurfaceType::ALL)?;
        let origin = (surface_origin(entry) + surface_loc).to_f64();
        Some((surface, origin))
    }

    /// Points the pointer at whatever is under it now. Windows, popups and
    /// layers come, go and move under a resting pointer; without this, scroll
    /// events keep going to the old surface until the pointer is moved.
    pub fn refresh_pointer_focus(&mut self) {
        if self.drag.is_some() || self.switcher.is_some() || self.overview_takes(self.pointer_pos) {
            return;
        }
        let focus = self.pointer_focus(self.pointer_pos);
        if focus == self.last_pointer_focus {
            return;
        }
        self.last_pointer_focus = focus.clone();
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let event = MotionEvent {
            location: self.pointer_pos,
            serial: self.next_serial(),
            // The clock libinput uses for real events.
            time: Clock::<Monotonic>::new().now().as_millis(),
        };
        let focus = focus.map(|(surface, origin)| (PointerTargetFocus::Surface(surface), origin));
        pointer.motion(self, focus, &event);
        pointer.frame(self);
    }

    /// Whether a fullscreen window covers the active workspace.
    pub fn fullscreen_active(&self) -> bool {
        self.windows.iter().any(|entry| {
            entry.workspace == self.active_workspace
                && entry.fullscreen
                && !entry.minimized
                && !entry.utility
        })
    }

    /// Mapped layer surface under a compositor-space point, with the origin
    /// of that surface in compositor-logical space.
    pub fn layer_surface_at(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let fullscreen = self.fullscreen_active();
        let map = layer_map_for_output(&self.output);
        // Topmost layer first (Overlay > Top > Bottom > Background), then
        // reverse mapping order within the layer (last mapped is on top).
        let order = [
            WlrLayer::Overlay,
            WlrLayer::Top,
            WlrLayer::Bottom,
            WlrLayer::Background,
        ];
        for wlr_layer in order {
            for layer in map.layers_on(wlr_layer).rev() {
                let Some(geom) = map.layer_geometry(layer) else {
                    continue;
                };
                if fullscreen && below_fullscreen(layer) {
                    continue;
                }
                if pos.x < geom.loc.x as f64
                    || pos.y < geom.loc.y as f64
                    || pos.x >= (geom.loc.x + geom.size.w) as f64
                    || pos.y >= (geom.loc.y + geom.size.h) as f64
                {
                    continue;
                }
                let local = Point::from((pos.x - geom.loc.x as f64, pos.y - geom.loc.y as f64));
                if let Some((surface, surface_loc)) =
                    layer.surface_under(local, WindowSurfaceType::ALL)
                {
                    let origin = Point::from((
                        geom.loc.x as f64 + surface_loc.x as f64,
                        geom.loc.y as f64 + surface_loc.y as f64,
                    ));
                    tracing::debug!(surface = ?surface.id(), "pointer over layer surface");
                    return Some((surface, origin));
                }
            }
        }
        None
    }

    /// Handles a click landing on a layer surface: gives it keyboard focus
    /// when it requests keyboard interactivity (Exclusive or OnDemand).
    /// Returns true when a layer surface consumed the point, so the click
    /// must not focus a window underneath.
    pub fn focus_layer_at(&mut self, pos: Point<f64, Logical>, serial: Serial) -> bool {
        match self.layer_surface_at(pos) {
            Some((surface, _)) => self.focus_layer_surface(&surface, serial),
            None => false,
        }
    }

    /// Whether `surface` belongs to a layer surface, which gets the keyboard
    /// if it wants it.
    pub fn focus_layer_surface(&mut self, surface: &WlSurface, serial: Serial) -> bool {
        let layer = self.output_of_layer(surface).and_then(|output| {
            layer_map_for_output(&output)
                .layer_for_surface(surface, WindowSurfaceType::ALL)
                .cloned()
        });
        let Some(layer) = layer else {
            return false;
        };
        if layer.can_receive_keyboard_focus() {
            let keyboard = self.keyboard.clone();
            keyboard.set_focus(
                self,
                Some(FocusTarget::Surface(layer.wl_surface().clone())),
                serial,
            );
        }
        true
    }

    pub fn layer_has_keyboard(&self) -> bool {
        let Some(FocusTarget::Surface(surface)) = self.keyboard.current_focus() else {
            return false;
        };
        self.output_of_layer(&surface).is_some()
    }

    /// Restores keyboard focus to the active window (used after a layer
    /// surface with keyboard interactivity goes away or session unlock).
    pub fn restore_window_keyboard_focus(&mut self, serial: Serial) {
        if self.locked {
            let target = self.lock_surface().map(FocusTarget::Surface);
            let keyboard = self.keyboard.clone();
            keyboard.set_focus(self, target, serial);
            return;
        }
        let target = self
            .focused_window()
            .and_then(|id| self.windows.iter().find(|entry| entry.id == id))
            .and_then(|entry| self.focus_target_of(entry));
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, target, serial);
    }

    fn focus_target_of(&self, entry: &WindowEntry) -> Option<FocusTarget> {
        if let Some(x11) = entry.window.x11_surface() {
            Some(FocusTarget::X11(x11.clone()))
        } else {
            entry
                .window
                .wl_surface()
                .map(|surface| FocusTarget::Surface(surface.into_owned()))
        }
    }

    /// Starts full pointer + keyboard seat grabs for an xdg_popup grab
    /// request. Nested popups stack inside smithay's `PopupManager`.
    pub fn begin_popup_grab(&mut self, popup: PopupSurface, serial: Serial) {
        // A grab would redirect the lock screen's keyboard input.
        if self.locked {
            return;
        }
        let kind = PopupKind::Xdg(popup);
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        let grab = match self.popup_manager.grab_popup(
            FocusTarget::Surface(root),
            kind,
            &self.seat,
            serial,
        ) {
            Ok(grab) => grab,
            Err(err) => {
                tracing::warn!(error = %err, "popup grab denied");
                return;
            }
        };
        let keyboard_grab = PopupKeyboardGrab::new(&grab);
        let pointer_grab = PopupPointerGrab::new(&grab);
        let keyboard = self.keyboard.clone();
        let pointer = self.seat.get_pointer();
        keyboard.set_grab(self, keyboard_grab, serial);
        if let Some(pointer) = pointer {
            pointer.set_grab(self, pointer_grab, serial, PointerFocus::Clear);
        }
        self.popup_grab = Some(grab);
    }

    /// Drops the grab record once the client destroyed all its popups.
    pub fn cleanup_popup_grab(&mut self) {
        if self.popup_grab.as_ref().is_some_and(PopupGrab::has_ended) {
            self.popup_grab = None;
        }
    }

    /// Dismisses the active popup grab chain (Escape). Returns true when a
    /// grab was active and has been released.
    pub fn dismiss_popup_grab(&mut self) -> bool {
        let Some(mut grab) = self.popup_grab.take() else {
            return false;
        };
        if grab.has_ended() {
            return true;
        }
        let _ = grab.ungrab(PopupUngrabStrategy::All);
        let serial = self.next_serial();
        let keyboard = self.keyboard.clone();
        let pointer = self.seat.get_pointer();
        if let Some(pointer) = pointer {
            pointer.unset_grab(self, serial, 0);
        }
        keyboard.unset_grab(self);
        true
    }

    /// Raises a window to the top and gives it keyboard focus plus activation.
    pub fn focus_window(&mut self, index: usize, serial: Serial) {
        let entry = self.windows.remove(index);
        self.windows.push(entry);
        self.focus_in_place(self.windows.len() - 1, serial);
    }

    /// Focus follows mouse: focuses the window under the pointer. It is not
    /// raised, so crossing a tile does not bury a floating window.
    pub fn focus_hovered(&mut self) {
        if !self.config.input.mouse.focus_follows_mouse
            || self.locked
            || self.popup_grab.as_ref().is_some_and(|g| !g.has_ended())
            || self.layer_surface_at(self.pointer_pos).is_some()
        {
            return;
        }
        let Some(index) = self.window_at(self.pointer_pos) else {
            return;
        };
        let entry = &self.windows[index];
        if entry.override_redirect {
            return;
        }
        let layer = self
            .keyboard
            .current_focus()
            .and_then(|target| target.wl_surface().map(|surface| surface.into_owned()))
            .and_then(|surface| {
                layer_map_for_output(&self.output_of_layer(&surface)?)
                    .layer_for_surface(&surface, WindowSurfaceType::ALL)
                    .map(|layer| layer.cached_state().keyboard_interactivity)
            });
        match layer {
            // Launchers and the like keep the keyboard until they close.
            Some(KeyboardInteractivity::Exclusive) => return,
            Some(_) => {}
            None if self.focused == Some(entry.id) => return,
            None => {}
        }
        let serial = self.next_serial();
        self.focus_in_place(index, serial);
    }

    /// Focuses a window without changing the stacking order.
    fn focus_in_place(&mut self, index: usize, serial: Serial) {
        let entry = &mut self.windows[index];
        entry.dirty = true;
        let id = entry.id;
        let workspace = entry.workspace;
        let target = self.focus_target_of(&self.windows[index]);
        // Borders change, and raising exposes pixels of the window underneath.
        self.full_damage = true;
        self.focused = Some(id);
        self.focus_history.retain(|other| *other != id);
        self.focus_history.push(id);
        self.layouts[workspace].set_focus(id);
        self.workspace_focus[workspace] = Some(id);
        let keyboard = self.keyboard.clone();
        // The lock screen keeps the keyboard; `unlock` focuses this window.
        if let Some(target) = target
            && !self.locked
        {
            keyboard.set_focus(self, Some(target), serial);
        }
        for entry in &self.windows {
            let active = entry.id == id;
            // set_activated only touches the pending state; send the new
            // activation to clients (protocol: activation travels with
            // configure events).
            if entry.window.set_activated(active)
                && let Some(toplevel) = entry.window.toplevel()
            {
                toplevel.send_configure();
            }
            // Mirror focus into the zwlr taskbar handles.
            entry.zwlr.send_activated(active);
        }
    }

    /// Id of the focused window, if it lives on the active workspace.
    pub fn focused_window(&self) -> Option<WindowId> {
        let id = self.focused?;
        self.windows
            .iter()
            .any(|entry| entry.id == id && entry.workspace == self.active_workspace)
            .then_some(id)
    }

    /// Visible windows of `workspace` in a stable focus order: tiled windows
    /// in layout tree order followed by floating windows ordered by id.
    /// Minimized and utility windows are skipped.
    pub(crate) fn focus_order(&self, workspace: usize) -> Vec<WindowId> {
        let visible = |id: WindowId| {
            self.windows.iter().any(|entry| {
                entry.id == id
                    && entry.workspace == workspace
                    && !entry.minimized
                    && !entry.utility
                    && !entry.override_redirect
            })
        };
        let mut order: Vec<WindowId> = self.layouts[workspace]
            .order()
            .into_iter()
            .filter(|id| visible(*id))
            .collect();
        let mut floating: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|entry| {
                entry.workspace == workspace
                    && entry.floating
                    && !entry.minimized
                    && !entry.utility
                    && !entry.override_redirect
            })
            .map(|entry| entry.id)
            .collect();
        floating.sort_unstable();
        for id in floating {
            if !order.contains(&id) {
                order.push(id);
            }
        }
        order
    }

    /// Drops keyboard focus and clears activation on every window.
    pub(crate) fn clear_focus(&mut self, serial: Serial) {
        self.focused = None;
        if !self.locked {
            let keyboard = self.keyboard.clone();
            keyboard.set_focus(self, None, serial);
            self.sync_selection_focus();
        }
        for entry in &mut self.windows {
            if entry.window.set_activated(false)
                && let Some(toplevel) = entry.window.toplevel()
            {
                toplevel.send_configure();
            }
            entry.zwlr.send_activated(false);
        }
    }

    /// Moves focus to the next/previous window of the active workspace.
    ///
    /// The cycle follows a stable order — tiled windows in layout tree order
    /// followed by floating windows ordered by id — so changing focus (which
    /// raises the focused window in z-order) never reshuffles the cycle.
    /// Minimized and utility windows are skipped.
    pub fn cycle_focus(&mut self, delta: i32, serial: Serial) {
        let order = self.focus_order(self.active_workspace);
        if order.is_empty() {
            return;
        }
        let current = self
            .focused
            .and_then(|id| order.iter().position(|w| *w == id));
        let len = order.len() as i32;
        let idx = match current {
            Some(pos) => (pos as i32 + delta).rem_euclid(len) as usize,
            None if delta > 0 => 0,
            None => (len - 1) as usize,
        };
        let id = order[idx];
        let Some(index) = self.windows.iter().position(|entry| entry.id == id) else {
            return;
        };
        self.focus_window(index, serial);
    }

    /// Swaps the focused window with its neighbour in tree order
    /// (`delta` +1 next, -1 previous, wrapping). Floating windows live
    /// outside the tree and are skipped.
    pub fn swap_focused(&mut self, delta: i32) {
        let Some(id) = self.focused_window() else {
            return;
        };
        let workspace = self.active_workspace;
        let order = self.layouts[workspace].order();
        let Some(pos) = order.iter().position(|w| *w == id) else {
            return;
        };
        let len = order.len() as i32;
        let idx = (pos as i32 + delta).rem_euclid(len) as usize;
        if self.layouts[workspace].swap(id, order[idx]) {
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Resizes the workspace set after a config reload. Growing appends
    /// empty workspaces; shrinking moves windows from removed workspaces onto
    /// the last remaining one (keeping floating state) and clamps the active
    /// workspace.
    pub fn set_workspace_count(&mut self, count: usize) {
        let count = count.max(1);
        if count == self.layouts.len() {
            return;
        }
        if count < self.layouts.len() {
            let last = count - 1;
            for pos in 0..self.windows.len() {
                if self.windows[pos].workspace >= count {
                    let id = self.windows[pos].id;
                    let entry = &self.windows[pos];
                    // Minimized and utility windows hold no tile.
                    let tiled = !entry.floating && !entry.minimized && !entry.utility;
                    self.windows[pos].workspace = last;
                    self.windows[pos].dirty = true;
                    if tiled {
                        let focus = self.layouts[last].focus();
                        let orientation = self.insert_orientation(last);
                        self.layouts[last].insert(id, focus, orientation);
                    }
                }
            }
            self.layouts.truncate(count);
            self.workspace_focus.truncate(count);
            if self.active_workspace >= count {
                self.active_workspace = last;
                let serial = self.next_serial();
                if let Some(id) = self.focus_order(last).into_iter().next() {
                    if let Some(pos) = self.windows.iter().position(|entry| entry.id == id) {
                        self.focus_window(pos, serial);
                    }
                } else {
                    self.clear_focus(serial);
                }
            }
        } else {
            let (gaps_in, gaps_out) = self.config.gaps();
            let default_mode = self.config.layout;
            self.layouts.resize_with(count, || {
                let mut layout = Layout::new();
                layout.set_gaps(gaps_in, gaps_out);
                layout.set_mode(default_mode);
                layout
            });
            self.workspace_focus.resize(count, None);
        }
        self.repair_screens();
        self.layout_dirty = true;
        self.full_damage = true;
    }

    /// Re-sends the output size to active lock surfaces (called on output
    /// resize while locked).
    pub fn resize_lock_surfaces(&mut self) {
        let size = self.output_size;
        let size = Size::from((size.w.max(0) as u32, size.h.max(0) as u32));
        for surface in &self.lock_surfaces {
            surface.with_pending_state(|state| {
                state.size = Some(size);
            });
            surface.send_configure();
        }
    }

    /// The scale of the screen a surface is on.
    fn scale_for(&self, surface: &WlSurface) -> f64 {
        if self.screens.is_empty() {
            return self.output.current_scale().fractional_scale();
        }
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        let window = (self.windows.iter())
            .find(|entry| entry.window.wl_surface().is_some_and(|s| *s == root))
            .map(|entry| self.output_of_workspace(entry.workspace).clone());
        window
            .or_else(|| self.output_of_layer(&root))
            .unwrap_or_else(|| self.output.clone())
            .current_scale()
            .fractional_scale()
    }

    /// Current tiling zone (output area minus layer-shell exclusive zones).
    pub fn tiling_zone(&self) -> Rectangle<i32, Logical> {
        let mut map = layer_map_for_output(&self.output);
        map.arrange();
        usable_zone(&map)
    }

    /// Re-arranges layer surfaces and re-applies window geometry whenever the
    /// usable workarea changed (a bar mapped/destroyed/restyled, output
    /// resized) or a layout change is pending. Called once per compositor
    /// tick so every panel/dock automatically scales the window layout.
    pub fn update_workarea(&mut self) {
        let output = self.output.clone();
        let mut map = layer_map_for_output(&output);
        map.arrange();
        let zone = usable_zone(&map);
        drop(map);
        let zone_changed = self
            .last_tiling_zone
            .is_none_or(|z| z.loc != zone.loc || z.size != zone.size);
        if self.layout_dirty || zone_changed {
            self.layout_dirty = false;
            tracing::debug!(?zone, "tiling zone");
            self.last_tiling_zone = Some(zone);
            self.apply_layout(zone);
            self.enter_screens();
        }
    }

    /// Tells the programs which screen their windows are on.
    fn enter_screens(&self) {
        for entry in &self.windows {
            if !self.workspace_visible(entry.workspace) {
                continue;
            }
            let on = self.output_of_workspace(entry.workspace);
            entry.window.with_surfaces(|surface, _| {
                for output in self.outputs().filter(|output| *output != on) {
                    output.leave(surface);
                }
                on.enter(surface);
            });
        }
    }

    /// Switches the displayed workspace and refocuses its windows.
    pub fn switch_workspace(&mut self, index: usize, serial: Serial) {
        if index >= self.layouts.len() || index == self.active_workspace {
            return;
        }
        // It is on another screen: go there.
        if let Some(screen) = self.elsewhere(index) {
            self.focus_screen(screen, None, serial);
            return;
        }
        let old = self.active_workspace;
        // Remember the focus of the workspace we leave.
        if let Some(id) = self.focused_window() {
            self.workspace_focus[self.active_workspace] = Some(id);
        }
        self.active_workspace = index;
        for entry in &mut self.windows {
            if entry.workspace == old && entry.stays() {
                entry.workspace = index;
                if self.workspace_focus[old] == Some(entry.id) {
                    self.workspace_focus[old] = None;
                }
            }
        }
        // Hyprland-style carousel: the incoming workspace slides in from
        // the direction of travel while the outgoing one slides out.
        let animation = &self.config.animations.workspace;
        let mut spring = crate::anim::Spring::workspace(animation);
        // Back again before the switch was over: turn around half-way.
        if let Some(running) = &self.ws_anim
            && running.prev == index
        {
            spring.start_at(1.0 - running.spring.value);
        }
        self.ws_anim = animation.enabled.then(|| WsAnim {
            prev: old,
            dir: if index > old { 1.0 } else { -1.0 },
            spring,
            held: false,
        });
        self.layout_dirty = true;
        self.full_damage = true;
        self.focus_workspace(index, serial);
    }

    /// Focuses the last focused window of a workspace, if alive.
    pub fn focus_workspace(&mut self, index: usize, serial: Serial) {
        let focus = self.workspace_focus[index];
        if let Some(id) = focus
            && let Some(idx) = self.windows.iter().position(|entry| {
                entry.id == id && entry.workspace == index && !entry.minimized && !entry.utility
            })
        {
            self.focus_window(idx, serial);
            return;
        }
        // No remembered focus: fall back to the first visible window on the
        // target workspace instead of dropping focus entirely.
        if let Some(id) = self.focus_order(index).into_iter().next()
            && let Some(idx) = self.windows.iter().position(|entry| entry.id == id)
        {
            self.focus_window(idx, serial);
            return;
        }
        // Empty workspace: drop keyboard focus entirely.
        self.clear_focus(serial);
    }

    /// Toggles the focused window between tiled and floating.
    ///
    /// Floating windows leave the dwindle tree, get a centered default
    /// rect and a fresh configure; toggling back re-inserts them into the
    /// layout and re-tiles the workspace.
    pub fn toggle_floating(&mut self, area: Rectangle<i32, Logical>) {
        let Some(id) = self.focused_window() else {
            return;
        };
        // Snapshot what the rebalance needs before the mutable borrow below;
        // insert_orientation reads the whole state.
        let Some(workspace) = self
            .windows
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.workspace)
        else {
            return;
        };
        let floating = self.windows.iter().any(|e| e.id == id && e.floating);
        let orientation = self.insert_orientation(workspace);
        let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) else {
            return;
        };
        entry.special = None;
        entry.pseudo = None;
        entry.fx.next_motion = Some(crate::anim::MotionKind::Floating);
        if floating {
            let focus = self.layouts[workspace].focus();
            self.layouts[workspace].insert(id, focus, orientation);
            entry.floating = false;
            entry.pinned = false;
            entry.restore_rect = None;
        } else {
            self.layouts[workspace].remove(id);
            entry.floating = true;
            entry.restore_rect = None;
            let old_rect = entry.rect;
            let size = Size::from((800.min(area.size.w.max(1)), 600.min(area.size.h.max(1))));
            entry.loc = Point::from((
                area.loc.x + (area.size.w - size.w) / 2,
                area.loc.y + (area.size.h - size.h) / 2,
            ));
            entry.rect = Rectangle::new(entry.loc, size);
            entry.animate_from(old_rect, &self.config.animations);
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                });
                toplevel.send_configure();
            }
        }
        entry.dirty = true;
        self.layout_dirty = true;
        self.full_damage = true;
    }

    /// Keeps the focused window on the screen when the workspace changes. A tile
    /// has to float for that.
    pub fn toggle_pinned(&mut self, area: Rectangle<i32, Logical>) {
        let of = |state: &Self, id| state.windows.iter().position(|entry| entry.id == id);
        let Some(id) = self.focused_window() else {
            return;
        };
        let Some(at) = of(self, id) else { return };
        let pinned = !self.windows[at].stays();
        if pinned && !self.windows[at].floating {
            self.toggle_floating(area);
        }
        // Floating may have put it somewhere else in the order.
        if let Some(at) = of(self, id) {
            self.windows[at].pinned = pinned;
            self.windows[at].special = None;
        }
    }

    /// Tiling algorithm used by the active workspace.
    pub fn active_layout(&self) -> LayoutMode {
        self.layouts[self.active_workspace].mode()
    }

    /// Switches the active workspace to `mode` and queues a relayout.
    pub fn set_layout_mode(&mut self, mode: LayoutMode) {
        let workspace = self.active_workspace;
        if self.layouts[workspace].mode() != mode {
            self.layouts[workspace].set_mode(mode);
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Cycles the active workspace layout (`spiral -> master -> grid`).
    pub fn cycle_layout(&mut self) -> LayoutMode {
        let next = self.active_layout().next();
        self.set_layout_mode(next);
        next
    }

    /// Indices of workspaces that currently hold at least one visible window.
    pub fn occupied_tags(&self) -> Vec<usize> {
        let mut occupied: Vec<usize> = self
            .windows
            .iter()
            .filter(|entry| !entry.utility && !entry.minimized)
            .map(|entry| entry.workspace)
            .collect();
        occupied.sort_unstable();
        occupied.dedup();
        occupied
    }

    /// Index of the window owning a toplevel surface, if mapped.
    fn window_index_by_surface(&self, surface: &WlSurface) -> Option<usize> {
        self.windows.iter().position(|entry| {
            entry
                .window
                .wl_surface()
                .is_some_and(|s| s.id() == surface.id())
        })
    }

    /// `(id, states)` of the window owning `surface`, for state-change
    /// requests that keep the other flags.
    fn window_states_of(&self, surface: &WlSurface) -> Option<(WindowId, WindowStates)> {
        self.window_index_by_surface(surface).map(|index| {
            let entry = &self.windows[index];
            (
                entry.id,
                WindowStates {
                    maximized: entry.maximized,
                    fullscreen: entry.fullscreen,
                    minimized: entry.minimized,
                },
            )
        })
    }

    /// Applies compositor-side window state (maximized/fullscreen/minimized):
    /// updates the pending xdg state bits, mirrors the flags into the zwlr
    /// taskbar handles and schedules a reconfigure. Geometry is reconciled on
    /// the next layout pass: fullscreen covers the output, maximized the
    /// tiling zone, minimized windows are not rendered or hit-tested.
    pub fn set_window_states(&mut self, id: WindowId, states: WindowStates) {
        tracing::info!(
            id,
            max = states.maximized,
            fs = states.fullscreen,
            min = states.minimized,
            "set_window_states"
        );
        let Some(index) = self.windows.iter().position(|entry| entry.id == id) else {
            return;
        };
        let zone = usable_zone(&layer_map_for_output(&self.output));
        let output_size = self.output_size;
        let (changed, was_minimized, workspace, floating) = {
            let entry = &mut self.windows[index];
            let changed = entry.maximized != states.maximized
                || entry.fullscreen != states.fullscreen
                || entry.minimized != states.minimized;
            let was_minimized = entry.minimized;
            if (entry.maximized, entry.fullscreen) != (states.maximized, states.fullscreen) {
                entry.fx.next_motion = Some(crate::anim::MotionKind::Fullscreen);
            }
            entry.maximized = states.maximized;
            entry.fullscreen = states.fullscreen;
            entry.minimized = states.minimized;
            entry
                .zwlr
                .send_states(states.maximized, states.minimized, states.fullscreen);
            // Never send a configure without a real size: before the first
            // layout pass the entry's rect is still 0×0, which made clients
            // (notably kitty) react with set_maximized on map.
            let size = if entry.rect.size.w > 0 && entry.rect.size.h > 0 {
                entry.rect.size
            } else if entry.fullscreen {
                output_size
            } else {
                zone.size
            };
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                    if states.maximized {
                        state.states.set(xdg_toplevel::State::Maximized);
                    } else {
                        state.states.unset(xdg_toplevel::State::Maximized);
                    }
                    if states.fullscreen {
                        state.states.set(xdg_toplevel::State::Fullscreen);
                    } else {
                        state.states.unset(xdg_toplevel::State::Fullscreen);
                    }
                });
                toplevel.send_configure();
            } else if let Some(x11) = entry.window.x11_surface() {
                let _ = x11.set_maximized(states.maximized);
                let _ = x11.set_fullscreen(states.fullscreen);
                let _ = x11.set_suspended(states.minimized);
            }
            if changed {
                entry.dirty = true;
            }
            (changed, was_minimized, entry.workspace, entry.floating)
        };
        let minimizing = !was_minimized && states.minimized;
        let restoring = was_minimized && !states.minimized;
        if minimizing {
            self.animate_hide(index);
        } else if restoring {
            self.animate_show(index);
        }
        if !floating {
            if minimizing {
                // A minimized tiled window gives up its tile so the other
                // windows expand to fill the space; restoring re-inserts it.
                self.layouts[workspace].remove(id);
            } else if restoring && !self.layouts[workspace].contains(id) {
                let focus = self.layouts[workspace].focus();
                let orientation = self.insert_orientation(workspace);
                self.layouts[workspace].insert(id, focus, orientation);
            }
        }
        if changed {
            self.layout_dirty = true;
            self.full_damage = true;
        }
        if minimizing && self.focused == Some(id) {
            self.advance_focus_from(id);
        }
        if changed && states.fullscreen && !states.minimized {
            // Focus that follows the mouse does not raise, and neighbours
            // must not stay on top of a fullscreen window.
            let entry = self.windows.remove(index);
            self.windows.push(entry);
        }
    }

    /// Moves focus off `id` (for example after minimizing/unmapping it):
    /// picks the next visible window on the active workspace, or clears focus.
    fn advance_focus_from(&mut self, id: WindowId) {
        if self.focused != Some(id) {
            return;
        }
        let serial = self.next_serial();
        if let Some(next_id) = self
            .focus_order(self.active_workspace)
            .into_iter()
            .find(|next| *next != id)
            && let Some(index) = self.windows.iter().position(|entry| entry.id == next_id)
        {
            self.focus_window(index, serial);
            return;
        }
        self.clear_focus(serial);
    }

    /// Toggles the focused window between maximized and tiled. Maximizing
    /// a minimized window restores it.
    pub fn toggle_maximized(&mut self) {
        let Some((id, mut states)) = self.focused_states() else {
            return;
        };
        states.maximized = !states.maximized;
        states.minimized = false;
        self.set_window_states(id, states);
    }

    /// Toggles the focused window between fullscreen and tiled.
    pub fn toggle_fullscreen(&mut self) {
        let Some((id, mut states)) = self.focused_states() else {
            return;
        };
        states.fullscreen = !states.fullscreen;
        self.set_window_states(id, states);
    }

    /// Toggles the focused window between minimized and restored; restoring
    /// also refocuses (and raises) it.
    pub fn toggle_minimized(&mut self) {
        let Some((id, mut states)) = self.focused_states() else {
            return;
        };
        states.minimized = !states.minimized;
        self.set_window_states(id, states);
        if !states.minimized {
            // Restored: raise and refocus so it becomes visible and usable.
            if let Some(index) = self.windows.iter().position(|entry| entry.id == id) {
                let serial = self.next_serial();
                self.focus_window(index, serial);
            }
        }
    }

    /// Dwindle split direction for the next insert on `workspace`: a wide
    /// focused window splits side-by-side (Horizontal), a tall one stacks
    /// (Vertical). Chaining this over successive inserts produces the
    /// Hyprland-style spiral. Unknown focus falls back to Horizontal.
    pub(crate) fn insert_orientation(&self, workspace: usize) -> Orientation {
        let Some(id) = self.layouts[workspace].focus() else {
            return Orientation::Horizontal;
        };
        let Some(entry) = self.windows.iter().find(|e| e.id == id && !e.floating) else {
            return Orientation::Horizontal;
        };
        if entry.rect.size.w >= entry.rect.size.h {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        }
    }

    pub(crate) fn states_of(&self, id: WindowId) -> Option<WindowStates> {
        let entry = self.windows.iter().find(|entry| entry.id == id)?;
        Some(WindowStates {
            maximized: entry.maximized,
            fullscreen: entry.fullscreen,
            minimized: entry.minimized,
        })
    }

    /// `(id, states)` of the focused window, if any.
    fn focused_states(&self) -> Option<(WindowId, WindowStates)> {
        let id = self.focused_window()?;
        let entry = self.windows.iter().find(|entry| entry.id == id)?;
        Some((
            id,
            WindowStates {
                maximized: entry.maximized,
                fullscreen: entry.fullscreen,
                minimized: entry.minimized,
            },
        ))
    }

    /// Moves the focused window of the active workspace to `index`.
    pub fn move_focused_to_workspace(&mut self, index: usize) {
        if let Some(id) = self.focused_window() {
            if index < self.layouts.len() {
                self.release_special(id);
            }
            self.move_window_to_workspace(id, index);
        }
    }

    /// Moves `id` to workspace `index`, preserving floating state and keeping
    /// focus + `workspace_focus` consistent (also used by window rules).
    pub fn move_window_to_workspace(&mut self, id: WindowId, index: usize) {
        if index >= self.layouts.len() {
            return;
        }
        let Some(pos) = self.windows.iter().position(|entry| entry.id == id) else {
            return;
        };
        let from = self.windows[pos].workspace;
        if from == index {
            return;
        }
        // Somebody wants it there and not everywhere.
        self.windows[pos].pinned = false;
        let floating = self.windows[pos].floating;
        if !floating {
            self.layouts[from].remove(id);
            let focus = self.layouts[index].focus();
            let orientation = self.insert_orientation(index);
            self.layouts[index].insert(id, focus, orientation);
        }
        self.windows[pos].workspace = index;
        self.windows[pos].dirty = true;
        if index != self.active_workspace {
            let zone = usable_zone(&layer_map_for_output(&self.output));
            let rect = self.windows[pos].rect;
            let size = if self.windows[pos].fullscreen {
                self.output_size
            } else if floating {
                if self.windows[pos].maximized {
                    zone.size
                } else {
                    rect.size
                }
            } else {
                // Compute the real tile in the target layout so a client
                // mapped straight to a hidden workspace gets proper geometry.
                let mut tile = zone.size;
                self.layouts[index].for_each_window(zone, |window, rect| {
                    if window == id {
                        tile = rect.size;
                    }
                });
                tile
            };
            if let Some(toplevel) = self.windows[pos].window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                });
                toplevel.send_configure();
            }
        }
        if self.workspace_focus[index].is_none_or(|focused| {
            !self
                .windows
                .iter()
                .any(|entry| entry.id == focused && entry.workspace == index)
        }) {
            self.workspace_focus[index] = Some(id);
        }
        if self.workspace_focus[from] == Some(id) {
            self.workspace_focus[from] = None;
        }
        if from == self.active_workspace {
            let serial = self.next_serial();
            if self.focused == Some(id) {
                if let Some(next_id) = self
                    .focus_order(self.active_workspace)
                    .into_iter()
                    .find(|next| *next != id)
                {
                    if let Some(next_pos) =
                        self.windows.iter().position(|entry| entry.id == next_id)
                    {
                        self.focus_window(next_pos, serial);
                    }
                } else {
                    self.clear_focus(serial);
                }
            }
            self.layout_dirty = true;
            self.full_damage = true;
        } else if index == self.active_workspace {
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }

    /// Asks the focused window's client to close it.
    ///
    /// The client may refuse or ask to save first, so the window stays as it
    /// is; it fades out once the toplevel actually dies (`prune_dead`).
    pub fn close_focused(&mut self) {
        if let Some(id) = self.focused_window() {
            self.close_window(id);
        }
    }

    pub fn close_window(&mut self, id: WindowId) {
        if let Some(entry) = self.windows.iter().find(|entry| entry.id == id) {
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.send_close();
            } else if let Some(x11) = entry.window.x11_surface() {
                let _ = x11.close();
            }
        }
    }

    /// Assigns tile geometry from the layout and informs clients of new sizes.
    /// Flags (and removes from the tiling tree) helper toplevels that
    /// still map a 1×1 surface a second after mapping — wl-clipboard &
    /// friends would otherwise steal dwindle slots and starve real
    /// windows. Returns true when something was evicted (re-layout
    /// needed). If the focused window was evicted, focus moves to the
    /// next visible window.
    pub fn evict_utility_windows(&mut self) -> bool {
        let now = std::time::Instant::now();
        let mut evicted: Vec<WindowId> = Vec::new();
        let mut evicted_foreign: Vec<ForeignToplevelHandle> = Vec::new();
        for entry in &mut self.windows {
            if !entry.utility
                && now.duration_since(entry.born).as_secs_f64() > 1.0
                && let size = entry.window.geometry().size
                // A committed 1×1/2×2 buffer = helper surface. 0×0 means
                // "no buffer yet" (slow-starting clients like kitty) and
                // must never be evicted.
                && size.w >= 1
                && size.w <= 2
                && size.h >= 1
                && size.h <= 2
            {
                entry.utility = true;
                self.layouts[entry.workspace].remove(entry.id);
                tracing::info!(
                    title = %entry.title,
                    app_id = %entry.app_id,
                    "evicted utility toplevel from tiling"
                );
                // Tell taskbars the helper window is gone; it must not
                // linger as a (phantom-focused) entry.
                entry.zwlr.send_closed();
                evicted.push(entry.id);
                evicted_foreign.push(entry.foreign.clone());
            }
        }
        if evicted.is_empty() {
            return false;
        }
        for id in &evicted {
            if let Some(entry) = self.windows.iter().find(|entry| &entry.id == id) {
                self.zwlr_toplevel.remove(&entry.zwlr);
            }
        }
        for handle in &evicted_foreign {
            self.foreign_toplevel.remove_toplevel(handle);
        }
        for slot in &mut self.workspace_focus {
            if slot.is_some_and(|id| evicted.contains(&id)) {
                *slot = None;
            }
        }
        if let Some(focused) = self.focused
            && evicted.contains(&focused)
        {
            self.focused = None;
            if let Some(next_id) = self
                .focus_order(self.active_workspace)
                .into_iter()
                .find(|id| !evicted.contains(id))
                && let Some(index) = self.windows.iter().position(|entry| entry.id == next_id)
            {
                let serial = self.next_serial();
                self.focus_window(index, serial);
            } else {
                let serial = self.next_serial();
                self.clear_focus(serial);
            }
        }
        true
    }

    /// Applies matching `[[window_rule]]` entries once, on the first commit
    /// (the client sends title/app_id after creating the toplevel role).
    pub(crate) fn apply_window_rules(&mut self, id: WindowId) {
        let Some(index) = self.windows.iter().position(|entry| entry.id == id) else {
            return;
        };
        let app_id = self.windows[index].app_id.clone();
        let title = self.windows[index].title.clone();
        let rules: Vec<crate::config::WindowRule> = self
            .config
            .matching_rules(&app_id, &title)
            .cloned()
            .collect();
        // A window that cannot change its size does not fit into a tile.
        let fixed = self.windows[index]
            .window
            .toplevel()
            .and_then(|toplevel| fixed_size(toplevel.wl_surface()));
        if rules.is_empty() && fixed.is_none() {
            return;
        }
        let mut target_workspace = self.windows[index].workspace;
        let mut floating = fixed.map(|_| true);
        let mut opacity = None;
        let mut width = fixed.map(|size| size.w);
        let mut height = fixed.map(|size| size.h);
        for rule in &rules {
            if let Some(workspace) = rule.workspace {
                target_workspace = workspace.min(self.layouts.len() - 1);
            }
            if let Some(value) = rule.floating {
                floating = Some(value);
            }
            if let Some(value) = rule.opacity {
                opacity = Some(value);
            }
            if let Some(value) = rule.width {
                width = Some(value);
            }
            if let Some(value) = rule.height {
                height = Some(value);
            }
        }
        let zone = usable_zone(&layer_map_for_output(&self.output));
        if let Some(opacity) = opacity {
            self.windows[index].opacity = opacity;
        }
        let current_workspace = self.windows[index].workspace;
        let entry_floating = self.windows[index].floating;
        let wants_floating = floating.unwrap_or(entry_floating);
        if wants_floating && !entry_floating {
            self.layouts[current_workspace].remove(id);
            let entry = &mut self.windows[index];
            entry.floating = true;
            let size = Size::from((
                width.unwrap_or(800).min(zone.size.w.max(1)),
                height.unwrap_or(600).min(zone.size.h.max(1)),
            ));
            let loc = Point::from((
                zone.loc.x + (zone.size.w - size.w) / 2,
                zone.loc.y + (zone.size.h - size.h) / 2,
            ));
            entry.loc = loc;
            entry.rect = Rectangle::new(loc, size);
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                });
                toplevel.send_configure();
            }
        } else if !wants_floating && entry_floating {
            let entry = &mut self.windows[index];
            entry.floating = false;
            let focus = self.layouts[current_workspace].focus();
            self.layouts[current_workspace].insert(id, focus, Orientation::Horizontal);
        } else if wants_floating && (width.is_some() || height.is_some()) {
            let entry = &mut self.windows[index];
            let size = Size::from((
                width.unwrap_or(entry.rect.size.w).min(zone.size.w.max(1)),
                height.unwrap_or(entry.rect.size.h).min(zone.size.h.max(1)),
            ));
            let loc = Point::from((
                zone.loc.x + (zone.size.w - size.w) / 2,
                zone.loc.y + (zone.size.h - size.h) / 2,
            ));
            entry.loc = loc;
            entry.rect = Rectangle::new(loc, size);
            if let Some(toplevel) = entry.window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.size = Some(size);
                });
                toplevel.send_configure();
            }
        }
        if target_workspace != self.windows[index].workspace {
            self.move_window_to_workspace(id, target_workspace);
        }
        if rules.iter().rev().find_map(|rule| rule.pinned) == Some(true) {
            self.windows[index].pinned = true;
        }
        self.windows[index].dirty = true;
        self.full_damage = true;
    }

    pub fn apply_layout(&mut self, area: Rectangle<i32, Logical>) {
        let workspace = self.active_workspace;
        let output_rect = Rectangle::from_size(self.output_size);
        let alone = self.screens.is_empty();
        let mut tiles: Vec<(WindowId, Rectangle<i32, Logical>)> = Vec::new();
        self.layouts[workspace].for_each_window(area, |id, rect| tiles.push((id, rect)));

        // What the pointer drags already moves in small steps.
        let drag = self.drag.as_ref().map(|grab| (grab.kind, grab.window));
        let animations = self.config.animations;
        let waiting = self.awaits_first_picture();
        self.layout_held = false;
        let mut held = false;
        let mut apply_rect = |entry: &mut WindowEntry, mut rect: Rectangle<i32, Logical>| {
            // A 0 in a configure means "choose your own size".
            rect.size.w = rect.size.w.max(1);
            rect.size.h = rect.size.h.max(1);
            let old_rect = entry.rect;
            // Otherwise there is a hole until the new window draws.
            if waiting && !entry.fullscreen && entry.ready() && old_rect.size.w > 0 {
                held |= old_rect != rect;
                return;
            }
            entry.loc = rect.loc;
            entry.rect = rect;
            let dragged = drag
                .is_some_and(|(kind, window)| kind == DragKind::TileEdges || window == entry.id);
            if !dragged {
                entry.animate_from(old_rect, &animations);
            }
            tracing::debug!(
                id = entry.id,
                cur = ?entry.window.geometry().size,
                ?rect,
                "apply_layout window"
            );
            if let Some(toplevel) = entry.window.toplevel() {
                let tiled = !entry.floating && !entry.fullscreen;
                toplevel.with_pending_state(|state| {
                    for flag in [
                        xdg_toplevel::State::TiledLeft,
                        xdg_toplevel::State::TiledRight,
                        xdg_toplevel::State::TiledTop,
                        xdg_toplevel::State::TiledBottom,
                    ] {
                        if tiled {
                            state.states.set(flag);
                        } else {
                            state.states.unset(flag);
                        }
                    }
                    state.size = Some(rect.size);
                });
                // Compares against the last configure sent, not against the
                // committed buffer: a slow client may still have to answer
                // an older configure with a different size.
                // A client that shrinks at once would leave a hole behind the
                // edge that is still on its way.
                entry.late_configure = entry.shrinking();
                if !entry.late_configure {
                    toplevel.send_pending_configure();
                }
            } else if let Some(x11) = entry.window.x11_surface()
                && (old_rect != rect || x11.geometry() != rect)
            {
                let _ = x11.configure(Some(rect));
            }
            entry.dirty = true;
        };
        for (id, rect) in tiles {
            let Some(entry) = self.windows.iter_mut().find(|entry| entry.id == id) else {
                continue;
            };
            if entry.minimized {
                entry.dirty = true;
                continue;
            }
            // Fullscreen covers the whole output. A tiled window's maximized
            // state is tracked/protocol-visible (taskbars, configure states)
            // but does not override its tile geometry: clients that start
            // maximized (e.g. kitty restoring a cached window-state) must
            // still tile side by side instead of covering each other.
            let rect = match entry.pseudo {
                _ if entry.fullscreen => output_rect,
                Some(size) => {
                    let (w, h) = (size.w.min(rect.size.w), size.h.min(rect.size.h));
                    let offset = ((rect.size.w - w) / 2, (rect.size.h - h) / 2);
                    Rectangle::new(rect.loc + Point::from(offset), Size::from((w, h)))
                }
                None => rect,
            };
            apply_rect(entry, rect);
        }
        // Floating windows bypass the tree but still honour maximized /
        // fullscreen and auto-fit the current workarea: when a bar maps,
        // disappears or changes height, floating windows are scaled down
        // (aspect-preserving) and clamped back inside the usable zone.
        for entry in self
            .windows
            .iter_mut()
            .filter(|entry| entry.floating && !entry.override_redirect)
            // Of several screens each one has a size of its own.
            .filter(|entry| alone || entry.workspace == workspace)
        {
            if entry.fullscreen || entry.maximized {
                if entry.restore_rect.is_none() {
                    entry.restore_rect = Some(entry.rect);
                }
                let rect = if entry.fullscreen { output_rect } else { area };
                apply_rect(entry, rect);
            } else {
                let base = entry.restore_rect.take().unwrap_or(entry.rect);
                let rect = fit_floating_rect(base, area);
                apply_rect(entry, rect);
            }
        }
        self.layout_held = held;
        // Tiles move and resize: repaint everything.
        self.full_damage = true;
    }
}

/// Origin of the window's surface tree. `entry.loc` is where the xdg window
/// geometry starts; CSD clients put shadow margins before it, and the
/// renderer offsets the buffer the same way.
fn surface_origin(entry: &WindowEntry) -> Point<i32, Logical> {
    entry.loc - entry.window.geometry().loc
}

fn entry_local(entry: &WindowEntry, pos: Point<f64, Logical>) -> Point<f64, Logical> {
    pos - surface_origin(entry).to_f64()
}

/// Layers a fullscreen window covers: bars and the like. Overlays (OSD,
/// notifications) stay, and so does a launcher that holds the keyboard.
pub fn below_fullscreen(layer: &DesktopLayerSurface) -> bool {
    layer.layer() != WlrLayer::Overlay
        && layer.cached_state().keyboard_interactivity != KeyboardInteractivity::Exclusive
}

/// Output area left over by exclusive layer surfaces. Clients choose their
/// exclusive zones freely, so the raw smithay zone can have a zero or
/// negative size; never let that reach the layout or a configure event.
pub(crate) fn usable_zone(map: &LayerMap) -> Rectangle<i32, Logical> {
    let mut zone = map.non_exclusive_zone();
    zone.size.w = zone.size.w.max(1);
    zone.size.h = zone.size.h.max(1);
    zone
}

/// The size of a window whose smallest and largest size are the same.
fn fixed_size(surface: &WlSurface) -> Option<Size<i32, Logical>> {
    with_states(surface, |states| {
        let mut cached = states
            .cached_state
            .get::<smithay::wayland::shell::xdg::SurfaceCachedState>();
        let limits = cached.current();
        let fixed = limits.min_size == limits.max_size;
        (fixed && limits.min_size.w > 0 && limits.min_size.h > 0).then_some(limits.min_size)
    })
}

/// Scales a floating window rect down (preserving aspect ratio) and clamps
/// its position so it stays fully inside the usable workarea.
fn fit_floating_rect(
    rect: Rectangle<i32, Logical>,
    area: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    if rect.size.w <= 0 || rect.size.h <= 0 || area.size.w <= 0 || area.size.h <= 0 {
        return rect;
    }
    let mut size = rect.size;
    if size.w > area.size.w || size.h > area.size.h {
        let scale = (area.size.w as f64 / size.w as f64)
            .min(area.size.h as f64 / size.h as f64)
            .min(1.0);
        size.w = ((size.w as f64 * scale).round() as i32).clamp(1, area.size.w);
        size.h = ((size.h as f64 * scale).round() as i32).clamp(1, area.size.h);
    }
    let max_x = area.loc.x + area.size.w - size.w;
    let max_y = area.loc.y + area.size.h - size.h;
    let loc = Point::from((
        rect.loc.x.clamp(area.loc.x, max_x.max(area.loc.x)),
        rect.loc.y.clamp(area.loc.y, max_y.max(area.loc.y)),
    ));
    Rectangle::new(loc, size)
}

/// Sends pending frame callbacks to a surface tree and its popups.
pub fn send_frames(surface: &WlSurface, time: u32) {
    send_tree_frames(surface, time);
    for (popup, _) in PopupManager::popups_for_surface(surface) {
        send_tree_frames(popup.wl_surface(), time);
    }
}

fn send_tree_frames(surface: &WlSurface, time: u32) {
    with_surface_tree_downward(
        surface,
        (),
        |_, _, &()| TraversalAction::DoChildren(()),
        |_surface, states, &()| {
            // Subsurfaces may not have committed user data yet.
            for callback in states
                .cached_state
                .get::<SurfaceAttributes>()
                .current()
                .frame_callbacks
                .drain(..)
            {
                callback.done(time);
            }
        },
        |_, _, &()| true,
    );
}

impl BufferHandler for Sora {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl XdgShellHandler for Sora {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        // No configure here (Hyprland-style): a 0x0-sized initial configure
        // makes some clients (kitty) answer with set_maximized and escape
        // tiling. The first configure goes out with the real tile geometry
        // right below, once the window has a dwindle slot.

        self.next_window_id += 1;
        let id = self.next_window_id;
        let index = self.windows.len();
        let (title, app_id) = Self::toplevel_meta(surface.wl_surface());
        tracing::info!(
            title,
            app_id,
            surface = %surface.wl_surface().id(),
            "toplevel mapped"
        );

        let workspace = self.active_workspace;
        let foreign = self
            .foreign_toplevel
            .new_toplevel::<Sora>(title.clone(), app_id.clone());
        let zwlr = self
            .zwlr_toplevel
            .new_handle::<Sora>(id, title.clone(), app_id.clone());
        self.windows.push(WindowEntry {
            id,
            window: Window::new_wayland_window(surface),
            alpha: crate::anim::Spring::appear(&self.config.animations.window_open),
            fx: crate::anim::WindowFx::new(&self.config.animations),
            motion: None,
            late_configure: false,
            snapshot: None,
            title,
            app_id,
            foreign,
            zwlr,
            loc: Point::from((0, 0)),
            rect: Rectangle::from_size(Size::from((0, 0))),
            workspace,
            floating: false,
            pinned: false,
            maximized: false,
            fullscreen: false,
            minimized: false,
            utility: false,
            opacity: 1.0,
            born: std::time::Instant::now(),
            rules_applied: false,
            restore_rect: None,
            override_redirect: false,
            special: None,
            pseudo: None,
            dirty: true,
        });
        let focus = self.layouts[workspace].focus();
        let orientation = self.insert_orientation(workspace);
        self.layouts[workspace].insert(id, focus, orientation);
        self.layout_dirty = true;
        self.full_damage = true;
        let serial = self.next_serial();
        self.focus_window(index, serial);
    }

    fn new_popup(&mut self, popup: PopupSurface, _positioner: PositionerState) {
        // Tracking lets the popup render above its parent and participate in
        // grabs/repositioning.
        let _ = self
            .popup_manager
            .track_popup(PopupKind::Xdg(popup.clone()));
        if let Err(err) = popup.send_configure() {
            tracing::warn!(error = %err, "failed to configure popup");
        }
    }

    fn popup_destroyed(&mut self, _surface: PopupSurface) {
        // Repaint what the popup covered.
        self.full_damage = true;
    }

    fn grab(&mut self, surface: PopupSurface, _seat: wl_seat::WlSeat, serial: Serial) {
        self.begin_popup_grab(surface, serial);
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some((id, mut states)) = self.window_states_of(surface.wl_surface()) {
            // Maximizing restores a minimized window.
            states.maximized = true;
            states.minimized = false;
            self.set_window_states(id, states);
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some((id, mut states)) = self.window_states_of(surface.wl_surface()) {
            states.maximized = false;
            self.set_window_states(id, states);
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        // Single-output compositor: the requested output is always ours.
        if let Some((id, mut states)) = self.window_states_of(surface.wl_surface()) {
            states.fullscreen = true;
            self.set_window_states(id, states);
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some((id, mut states)) = self.window_states_of(surface.wl_surface()) {
            states.fullscreen = false;
            self.set_window_states(id, states);
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some((id, mut states)) = self.window_states_of(surface.wl_surface()) {
            states.minimized = true;
            self.set_window_states(id, states);
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.positioner = positioner;
            state.geometry = positioner.get_geometry();
        });
        surface.send_repositioned(token);
    }

    fn title_changed(&mut self, surface: ToplevelSurface) {
        let (title, _) = Self::toplevel_meta(surface.wl_surface());
        let Some(index) = self.window_index_by_surface(surface.wl_surface()) else {
            return;
        };
        let entry = &mut self.windows[index];
        entry.title = title;
        entry.foreign.send_title(&entry.title);
        entry.foreign.send_done();
        entry.zwlr.send_title(&entry.title);
    }

    fn app_id_changed(&mut self, surface: ToplevelSurface) {
        let (_, app_id) = Self::toplevel_meta(surface.wl_surface());
        let Some(index) = self.window_index_by_surface(surface.wl_surface()) else {
            return;
        };
        let entry = &mut self.windows[index];
        entry.app_id = app_id;
        entry.foreign.send_app_id(&entry.app_id);
        entry.foreign.send_done();
        entry.zwlr.send_app_id(&entry.app_id);
    }
}

impl XdgDecorationHandler for Sora {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        self.force_server_side_decoration(&toplevel);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: Mode) {
        self.force_server_side_decoration(&toplevel);
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.force_server_side_decoration(&toplevel);
    }
}

impl Sora {
    /// Always advertises server-side decorations: clients must not draw
    /// their own titlebars/CSD frames; sora draws the thin SDF border.
    fn force_server_side_decoration(&mut self, toplevel: &ToplevelSurface) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(Mode::ServerSide);
        });
        // If this toplevel already has a real tile size, send a configure now
        // so a late decoration request gets the answer immediately. Before
        // the first layout pass the upcoming layout configure carries the
        // decoration mode together with the real geometry (never 0x0).
        let Some(index) = self.window_index_by_surface(toplevel.wl_surface()) else {
            return;
        };
        let size = self.windows[index].rect.size;
        if size.w <= 0 || size.h <= 0 {
            return;
        }
        toplevel.with_pending_state(|state| {
            if state.size.is_none() {
                state.size = Some(size);
            }
        });
        toplevel.send_configure();
    }
}

impl SelectionHandler for Sora {
    type SelectionUserData = ();

    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<SelectionSource>,
        _seat: Seat<Self>,
    ) {
        crate::xwayland::wayland_selection_changed(self, ty, source);
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        _user_data: &(),
    ) {
        crate::xwayland::send_wayland_selection_to_x11(self, ty, mime_type, fd);
    }
}

impl smithay::wayland::tablet_manager::TabletSeatHandler for Sora {}

impl PrimarySelectionHandler for Sora {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection_state
    }
}

impl wlr_data_control::DataControlHandler for Sora {
    fn data_control_state(&self) -> &wlr_data_control::DataControlState {
        &self.wlr_data_control_state
    }
}

impl ext_data_control::DataControlHandler for Sora {
    fn data_control_state(&self) -> &ext_data_control::DataControlState {
        &self.ext_data_control_state
    }
}

impl FractionalScaleHandler for Sora {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = self.scale_for(&surface);
        with_states(&surface, |states| {
            fractional_scale::with_fractional_scale(states, |fs| fs.set_preferred_scale(scale));
        });
    }
}

impl XdgActivationHandler for Sora {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.xdg_activation_state
    }

    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        token_data: XdgActivationTokenData,
        surface: WlSurface,
    ) {
        if token_data.timestamp.elapsed().as_secs() > 10 {
            return;
        }
        let Some(id) = self
            .windows
            .iter()
            .find(|entry| {
                let mut hit = false;
                entry
                    .window
                    .with_surfaces(|s, _| hit |= s.id() == surface.id());
                hit
            })
            .map(|entry| entry.id)
        else {
            return;
        };
        let workspace = self
            .windows
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.workspace)
            .unwrap_or(self.active_workspace);
        let serial = self.next_serial();
        if workspace != self.active_workspace {
            self.switch_workspace(workspace, serial);
        }
        let minimized = self
            .windows
            .iter()
            .find(|entry| entry.id == id)
            .is_some_and(|entry| entry.minimized);
        if minimized {
            let states = self
                .windows
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| WindowStates {
                    maximized: entry.maximized,
                    fullscreen: entry.fullscreen,
                    minimized: false,
                });
            if let Some(states) = states {
                self.set_window_states(id, states);
            }
        }
        if let Some(index) = self.windows.iter().position(|entry| entry.id == id) {
            self.focus_window(index, serial);
        }
        self.activation_state().remove_token(&token);
    }
}

impl DataDeviceHandler for Sora {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for Sora {}

impl ServerDndGrabHandler for Sora {
    fn send(&mut self, _mime_type: String, _fd: OwnedFd, _seat: Seat<Self>) {}
}

/// Marks a surface whose layer role object was destroyed.
struct LayerDestroyed(AtomicBool);

fn mark_layer_destroyed(surface: &WlSurface, destroyed: bool) {
    with_states(surface, |states| {
        states
            .data_map
            .insert_if_missing_threadsafe(|| LayerDestroyed(AtomicBool::new(false)));
        if let Some(flag) = states.data_map.get::<LayerDestroyed>()
            && flag.0.swap(destroyed, Ordering::Relaxed)
            && !destroyed
        {
            // The surface is used again: drop the stand-in size.
            let mut cached = states.cached_state.get::<LayerSurfaceCachedState>();
            cached.pending().size = Size::default();
        }
    });
}

impl CompositorHandler for Sora {
    fn new_surface(&mut self, surface: &WlSurface) {
        // smithay keeps validating the size of a layer surface whose role
        // object is already destroyed and kills the client for the usual
        // "destroy, then unmap" sequence (Quickshell popups). Hooks run in the
        // order they were added, so this one comes before that check.
        add_pre_commit_hook::<Self, _>(surface, |_, _, surface| {
            with_states(surface, |states| {
                if states
                    .data_map
                    .get::<LayerDestroyed>()
                    .is_some_and(|destroyed| destroyed.0.load(Ordering::Relaxed))
                {
                    let mut cached = states.cached_state.get::<LayerSurfaceCachedState>();
                    cached.pending().size = Size::from((1, 1));
                }
            });
        });
    }

    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        if let Some(state) = client.get_data::<ClientState>() {
            &state.compositor_state
        } else if let Some(xwayland) = client.get_data::<smithay::xwayland::XWaylandClientData>() {
            &xwayland.compositor_state
        } else {
            // Every client is let in with one of the two. Should one ever get in
            // without, it must not take the session with it.
            static STRAY: std::sync::OnceLock<CompositorClientState> = std::sync::OnceLock::new();
            tracing::error!("a client without state");
            STRAY.get_or_init(CompositorClientState::default)
        }
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popup_manager.commit(surface);
        let scale = self.scale_for(surface);
        with_states(surface, |states| {
            fractional_scale::with_fractional_scale(states, |fs| fs.set_preferred_scale(scale));
        });

        for entry in &mut self.windows {
            let mut hit = false;
            entry.window.with_surfaces(|other, _| {
                hit |= other.id() == surface.id();
            });
            if hit {
                entry.window.on_commit();
                entry.dirty = true;
            }
        }
        // Apply window rules once the client's app_id/title are known (they
        // arrive after the toplevel role is created, before the first commit).
        if let Some(id) = self
            .windows
            .iter()
            .find(|entry| {
                !entry.rules_applied
                    && entry
                        .window
                        .wl_surface()
                        .is_some_and(|s| s.id() == surface.id())
            })
            .map(|entry| entry.id)
        {
            if let Some(entry) = self.windows.iter_mut().find(|e| e.id == id) {
                entry.rules_applied = true;
            }
            self.apply_window_rules(id);
        }

        // Lock surfaces repaint through full-frame damage, like layer surfaces.
        if self.locked
            && self
                .lock_surfaces
                .iter()
                .chain(self.screens.iter().flat_map(|screen| &screen.lock_surfaces))
                .any(|ls| ls.wl_surface().id() == surface.id())
        {
            self.full_damage = true;
        }

        // Popups and subsurfaces of layer surfaces (bar menus, tooltips).
        let on = self.output_of_layer(surface);
        if on.is_some() {
            self.full_damage = true;
        }

        // Layer surfaces: arrange on every commit (this sends pending
        // configures) and send the initial configure on the first commit,
        // as the wlr-layer-shell protocol requires.
        if let Some(output) = on
            && layer_map_for_output(&output)
                .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                .is_some()
        {
            let mut map = layer_map_for_output(&output);
            map.arrange();
            // A bar restyle (height, position, exclusive zone) changes the
            // usable zone without any toplevel commit; flag a re-layout so
            // tiles and their borders follow the new bar geometry.
            let zone = usable_zone(&map);
            let changed = self
                .last_tiling_zone
                .is_none_or(|z| z.loc != zone.loc || z.size != zone.size);
            if changed {
                self.layout_dirty = true;
            }
            let initial_sent = with_states(surface, |states| {
                states
                    .data_map
                    .get::<LayerSurfaceData>()
                    .map(|data| locked(data).initial_configure_sent)
            });
            let layer = map
                .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                .cloned();
            if initial_sent == Some(false)
                && let Some(layer) = &layer
            {
                layer.layer_surface().send_configure();
            }
            // Exclusive-keyboard layers (lockscreens, modal panels) grab
            // keyboard focus when mapped/committed.
            drop(map);
            if let Some(layer) = layer
                && layer.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive
                && !self.locked
            {
                let keyboard = self.keyboard.clone();
                let focused = keyboard.current_focus().is_some_and(|f| {
                    f.wl_surface()
                        .is_some_and(|surface| surface.id() == layer.wl_surface().id())
                });
                if !focused {
                    let serial = self.next_serial();
                    keyboard.set_focus(
                        self,
                        Some(FocusTarget::Surface(layer.wl_surface().clone())),
                        serial,
                    );
                }
            }
            self.full_damage = true;
        }
    }
}

impl ForeignToplevelListHandler for Sora {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.foreign_toplevel
    }
}

impl KeyboardShortcutsInhibitHandler for Sora {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.shortcuts_inhibit
    }

    /// Only counts while the window has the focus, see `shortcuts_inhibited`.
    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        inhibitor.activate();
    }
}

impl Sora {
    /// The focused program wants all keys: a virtual machine, a remote desktop,
    /// or settings that wait for a new key combination.
    pub fn shortcuts_inhibited(&self) -> bool {
        self.keyboard
            .current_focus()
            .and_then(|focus| focus.wl_surface().map(|surface| surface.into_owned()))
            .and_then(|surface| self.seat.keyboard_shortcuts_inhibitor_for_surface(&surface))
            .is_some_and(|inhibitor| inhibitor.is_active())
    }
}

impl IdleInhibitHandler for Sora {
    /// Track inhibitor surfaces so power management (when it arrives) can
    /// ask whether anything is inhibiting idle. sora has no blanking of its
    /// own yet; the outer session (logind/DPMS) still owns the physical panel.
    fn inhibit(&mut self, surface: WlSurface) {
        if !self.idle_inhibitors.iter().any(|s| s == &surface) {
            tracing::info!("idle inhibitor added");
            self.idle_inhibitors.push(surface);
        }
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        let before = self.idle_inhibitors.len();
        self.idle_inhibitors.retain(|s| s != &surface);
        if self.idle_inhibitors.len() != before {
            tracing::info!("idle inhibitor removed");
        }
    }
}

impl crate::zwlr_toplevel::ZwlrToplevelHandler for Sora {
    fn zwlr_toplevel_state(&mut self) -> &mut crate::zwlr_toplevel::ZwlrToplevelState {
        &mut self.zwlr_toplevel
    }

    fn zwlr_activate_window(&mut self, window_id: WindowId) {
        let Some(index) = self.windows.iter().position(|entry| entry.id == window_id) else {
            return;
        };
        let workspace = self.windows[index].workspace;
        let minimized = self.windows[index].minimized;
        let serial = self.next_serial();
        // Activating a window on another workspace switches to it first.
        if workspace != self.active_workspace {
            self.switch_workspace(workspace, serial);
        }
        // Activating a minimized window restores it.
        if minimized {
            let Some(index) = self.windows.iter().position(|entry| entry.id == window_id) else {
                return;
            };
            let states = WindowStates {
                maximized: self.windows[index].maximized,
                fullscreen: self.windows[index].fullscreen,
                minimized: false,
            };
            self.set_window_states(window_id, states);
        }
        let Some(index) = self.windows.iter().position(|entry| entry.id == window_id) else {
            return;
        };
        self.focus_window(index, serial);
    }

    fn zwlr_close_window(&mut self, window_id: WindowId) {
        let Some(entry) = self.windows.iter().find(|entry| entry.id == window_id) else {
            return;
        };
        if let Some(toplevel) = entry.window.toplevel() {
            toplevel.send_close();
        } else if let Some(x11) = entry.window.x11_surface() {
            let _ = x11.close();
        }
    }

    fn zwlr_set_window_states(&mut self, window_id: WindowId, states: WindowStates) {
        self.set_window_states(window_id, states);
    }
}

impl WlrLayerShellHandler for Sora {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        output: Option<smithay::reexports::wayland_server::protocol::wl_output::WlOutput>,
        _layer: WlrLayer,
        namespace: String,
    ) {
        mark_layer_destroyed(surface.wl_surface(), false);
        // Without a wish it goes to the current screen. Mapping triggers an
        // arrange; the initial configure goes out on first commit.
        let output = (output.as_ref())
            .and_then(Output::from_resource)
            .filter(|output| self.outputs().any(|known| known == output))
            .unwrap_or_else(|| self.output.clone());
        let mut map = layer_map_for_output(&output);
        if let Err(err) = map.map_layer(&DesktopLayerSurface::new(surface, namespace.clone())) {
            tracing::warn!(error = %err, "failed to map layer surface");
            return;
        }
        tracing::info!(namespace, "layer surface mapped");
        // Exclusive zones change the tiling area: re-arrange and re-layout
        // so tiles shrink/grow around the new bar.
        self.layout_dirty = true;
        self.full_damage = true;
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        mark_layer_destroyed(surface.wl_surface(), true);
        let found = self.outputs().find_map(|output| {
            let map = layer_map_for_output(output);
            let layer = map.layers().find(|layer| layer.layer_surface() == &surface);
            Some((output.clone(), layer?.clone()))
        });
        if let Some((output, layer)) = found {
            let surface_id = layer.layer_surface().wl_surface().id();
            let had_focus = self.keyboard.current_focus().is_some_and(|focused| {
                focused
                    .wl_surface()
                    .is_some_and(|surface| surface.id() == surface_id)
            });
            layer_map_for_output(&output).unmap_layer(&layer);
            if had_focus {
                let serial = self.next_serial();
                self.restore_window_keyboard_focus(serial);
            }
            self.layout_dirty = true;
            self.full_damage = true;
        }
    }
}

impl ShmHandler for Sora {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl DmabufHandler for Sora {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        let format = dmabuf.format();
        if let Some(formats) = &self.dmabuf_formats
            && !formats.contains(&format)
        {
            tracing::warn!(?format, "linux-dmabuf import rejected: unsupported format");
            notifier.failed();
            return;
        }
        if let Some(node) = self.dmabuf_node {
            dmabuf.set_node(node);
        }
        tracing::debug!(?format, "linux-dmabuf buffer imported");
        let _ = notifier.successful::<Sora>();
    }
}

delegate_dmabuf!(Sora);

impl smithay::wayland::output::OutputHandler for Sora {
    // wl_output binding needs no extra handling in M1.
}

impl SeatHandler for Sora {
    type KeyboardFocus = FocusTarget;
    type PointerFocus = PointerTargetFocus;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&FocusTarget>) {
        let client =
            focused.and_then(|target| target.wl_surface().and_then(|surface| surface.client()));
        set_data_device_focus(&self.display_handle, seat, client.clone());
        set_primary_focus(&self.display_handle, seat, client);
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        if self.cursor_status != image {
            self.cursor_status = image;
            self.full_damage = true;
        }
    }
}

#[derive(Default)]
pub struct ClientState {
    compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, client_id: ClientId) {
        tracing::info!(?client_id, "client initialized");
    }

    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        tracing::info!(?client_id, ?reason, "client disconnected");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WindowRule;
    use crate::test_support::TestServer;

    fn area() -> Rectangle<i32, Logical> {
        Rectangle::from_size(Size::from((1000, 800)))
    }

    #[test]
    fn focus_cycle_is_stable_with_three_windows() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        server.toplevel("C", "app-c");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(server.state.focused, Some(ids[2]));
        let serial = server.state.next_serial();
        server.state.cycle_focus(-1, serial);
        assert_eq!(server.state.focused, Some(ids[1]));
        let serial = server.state.next_serial();
        server.state.cycle_focus(-1, serial);
        assert_eq!(server.state.focused, Some(ids[0]));
        let serial = server.state.next_serial();
        server.state.cycle_focus(-1, serial);
        assert_eq!(server.state.focused, Some(ids[2]));
        let serial = server.state.next_serial();
        server.state.cycle_focus(1, serial);
        assert_eq!(server.state.focused, Some(ids[0]));
    }

    #[test]
    fn a_pinned_window_follows_the_workspaces() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        server.state.apply_layout(area());
        let b = server.state.focused.unwrap();
        let of = |server: &TestServer| {
            let entry = server.state.windows.iter().find(|e| e.id == b).unwrap();
            (entry.workspace, entry.floating, entry.stays())
        };
        server.state.toggle_pinned(area());
        assert_eq!(of(&server), (0, true, true));
        for workspace in [2, 1, 0, 1] {
            let serial = server.state.next_serial();
            server.state.switch_workspace(workspace, serial);
            assert_eq!(of(&server), (workspace, true, true));
        }
        assert_eq!(server.state.focused, Some(b));
        // Sent to a workspace it stays there, and so does a tile.
        server.state.move_focused_to_workspace(2);
        assert_eq!(of(&server), (2, true, false));
        let serial = server.state.next_serial();
        server.state.switch_workspace(2, serial);
        server.state.toggle_pinned(area());
        server.state.toggle_floating(area());
        assert_eq!(of(&server), (2, false, false));
        let serial = server.state.next_serial();
        server.state.switch_workspace(0, serial);
        assert_eq!(of(&server).0, 2);
    }

    #[test]
    fn move_to_workspace_preserves_floating_and_focus() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        server.state.apply_layout(area());
        // Focus is on B; float it, then move it to workspace 1.
        server.state.toggle_floating(area());
        assert!(server.state.windows[1].floating);
        assert_eq!(server.state.focused, Some(ids[1]));
        server.state.move_focused_to_workspace(1);
        let moved = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[1])
            .unwrap();
        assert_eq!(moved.workspace, 1);
        assert!(moved.floating);
        assert!(!server.state.layouts[1].contains(ids[1]));
        assert_eq!(server.state.focused, Some(ids[0]));
        assert_eq!(server.state.workspace_focus[0], Some(ids[0]));
        assert_eq!(server.state.workspace_focus[1], Some(ids[1]));

        let serial = server.state.next_serial();
        server.state.switch_workspace(1, serial);
        assert_eq!(server.state.focused, Some(ids[1]));
        let serial = server.state.next_serial();
        server.state.switch_workspace(0, serial);
        assert_eq!(server.state.focused, Some(ids[0]));
    }

    #[test]
    fn a_window_of_one_size_floats_unless_a_rule_says_otherwise() {
        let mut server = TestServer::new();
        server.toplevel("tile", "app");
        let fixed = || crate::test_support::Command::FixedToplevel {
            width: 320,
            height: 200,
        };
        server.call(fixed());
        assert!(!server.state.windows[0].floating);
        assert!(server.state.windows[1].floating);
        assert_eq!(server.state.windows[1].rect.size, Size::from((320, 200)));
        let mut tiles = Vec::new();
        server.state.layouts[0].for_each_window(area(), |id, _| tiles.push(id));
        assert_eq!(tiles, [server.state.windows[0].id]);

        server.state.config.window_rules = vec![crate::config::WindowRule {
            floating: Some(false),
            ..Default::default()
        }];
        server.call(fixed());
        assert!(!server.state.windows[2].floating);
    }

    #[test]
    fn window_rules_apply_floating_size_opacity_and_workspace() {
        let mut server = TestServer::new();
        server.state.config.window_rules = vec![
            WindowRule {
                app_id: Some("kitty".to_string()),
                floating: Some(true),
                opacity: Some(0.8),
                width: Some(300),
                height: Some(200),
                ..WindowRule::default()
            },
            WindowRule {
                title: Some("special".to_string()),
                workspace: Some(2),
                ..WindowRule::default()
            },
        ];
        server.toplevel("normal", "kitty");
        let first_id = server.state.windows[0].id;
        let first = &server.state.windows[0];
        assert!(first.floating);
        assert_eq!(first.opacity, 0.8);
        assert_eq!(first.rect.size, Size::from((300, 200)));
        assert_eq!(first.loc, Point::from((350, 300)));
        assert!(!server.state.layouts[0].contains(first_id));

        server.toplevel("a special terminal", "foot");
        let second_id = server
            .state
            .windows
            .iter()
            .find(|e| e.app_id == "foot")
            .unwrap()
            .id;
        let second = server
            .state
            .windows
            .iter()
            .find(|e| e.id == second_id)
            .unwrap();
        assert_eq!(second.workspace, 2);
        // A window mapped to a hidden workspace must not steal focus.
        assert_eq!(server.state.focused, Some(first_id));
        assert_eq!(server.state.workspace_focus[2], Some(second_id));
    }

    #[test]
    fn closing_focused_window_focuses_next_window() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        assert_eq!(server.state.focused, Some(ids[1]));
        server.destroy_last_toplevel();
        server.state.prune_dead();
        assert_eq!(server.state.windows.len(), 1);
        assert_eq!(server.state.focused, Some(ids[0]));
        assert_eq!(server.state.workspace_focus[0], Some(ids[0]));
        assert!(server.state.layouts[0].contains(ids[0]));
    }

    #[test]
    fn switch_workspace_falls_back_to_first_visible_window() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        let id = server.state.windows[0].id;
        server.state.move_focused_to_workspace(1);
        assert_eq!(server.state.focused, None);
        server.state.workspace_focus[1] = None;
        let serial = server.state.next_serial();
        server.state.switch_workspace(1, serial);
        assert_eq!(server.state.focused, Some(id));
    }

    #[test]
    fn minimizing_frees_tile_and_advances_focus() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        // Focus is on B; minimizing it must remove it from the tile tree and
        // give the space + focus to A.
        server.state.toggle_minimized();
        let b = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[1])
            .unwrap();
        assert!(b.minimized);
        assert_eq!(server.state.focused, Some(ids[0]));
        assert!(!server.state.layouts[0].contains(ids[1]));
        assert!(server.state.layouts[0].contains(ids[0]));
        server.state.apply_layout(area());
        let a = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[0])
            .unwrap();
        assert_eq!(a.rect, area());

        // Restoring re-inserts it into the tiling tree.
        server.state.set_window_states(
            ids[1],
            WindowStates {
                maximized: false,
                fullscreen: false,
                minimized: false,
            },
        );
        assert!(server.state.layouts[0].contains(ids[1]));
        server.state.apply_layout(area());
        let a = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[0])
            .unwrap();
        let b = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[1])
            .unwrap();
        assert_eq!(a.rect.size.w + b.rect.size.w, 1000);
        assert!(a.rect.size.w > 0 && b.rect.size.w > 0);
    }

    #[test]
    fn floating_max_fullscreen_restores_floating_rect_and_respects_zone() {
        let mut server = TestServer::new();
        server.layer(30, 30, false);
        server.toplevel("term", "foot");
        let id = server.state.windows[0].id;
        let zone = server.state.tiling_zone();
        assert_eq!(zone.loc, Point::from((0, 30)));
        server.state.apply_layout(zone);

        // Toggle floating uses the tiling zone (not the whole output).
        server.state.toggle_floating(zone);
        let floating = server.state.windows[0].rect;
        assert_eq!(floating.size, Size::from((800, 600)));
        assert_eq!(floating.loc, Point::from((100, 115)));

        // Maximized floating window fills the tiling zone.
        server.state.toggle_maximized();
        server.state.apply_layout(zone);
        assert_eq!(
            server
                .state
                .windows
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .rect,
            zone
        );
        // Unmaximizing restores the original floating rect.
        server.state.toggle_maximized();
        server.state.apply_layout(zone);
        assert_eq!(
            server
                .state
                .windows
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .rect,
            floating
        );
        // Fullscreen covers the whole output, then restores.
        server.state.toggle_fullscreen();
        server.state.apply_layout(zone);
        assert_eq!(
            server
                .state
                .windows
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .rect,
            Rectangle::from_size(Size::from((1000, 800)))
        );
        server.state.toggle_fullscreen();
        server.state.apply_layout(zone);
        assert_eq!(
            server
                .state
                .windows
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .rect,
            floating
        );
    }

    #[test]
    fn taskbar_activate_switches_workspace_and_restores_minimized() {
        use crate::zwlr_toplevel::ZwlrToplevelHandler;
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        server.state.move_focused_to_workspace(1);
        assert_eq!(server.state.active_workspace, 0);
        // Activating a window on another workspace switches to it.
        ZwlrToplevelHandler::zwlr_activate_window(&mut server.state, ids[1]);
        assert_eq!(server.state.active_workspace, 1);
        assert_eq!(server.state.focused, Some(ids[1]));

        // Minimizing the only window on the workspace clears focus and frees
        // the tile; activating it from the taskbar restores + focuses it.
        server.state.toggle_minimized();
        assert_eq!(server.state.focused, None);
        assert!(!server.state.layouts[1].contains(ids[1]));
        ZwlrToplevelHandler::zwlr_activate_window(&mut server.state, ids[1]);
        assert!(
            !server
                .state
                .windows
                .iter()
                .find(|e| e.id == ids[1])
                .unwrap()
                .minimized
        );
        assert!(server.state.layouts[1].contains(ids[1]));
        assert_eq!(server.state.focused, Some(ids[1]));
    }

    #[test]
    fn unmapping_a_destroyed_layer_keeps_the_client() {
        let mut server = TestServer::new();
        server.layer(30, 30, true);
        server.call(crate::test_support::Command::UnmapLastLayer);
        assert_eq!(layer_map_for_output(&server.state.output).len(), 0);
        // A protocol error would have cut the client off.
        server.toplevel("still here", "app");
        assert_eq!(server.state.windows.len(), 1);
    }

    #[test]
    fn hovering_focuses_without_raising() {
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 400, 400);
        server.toplevel_buffered("b", "app", 400, 400);
        let state = &mut server.state;
        state.apply_layout(Rectangle::from_size(Size::from((1000, 800))));
        let order: Vec<WindowId> = state.windows.iter().map(|entry| entry.id).collect();
        assert_eq!(state.focused, Some(order[1]));
        let pointer = state.seat.get_pointer().unwrap();
        let over = state.windows[0].loc.to_f64() + Point::from((20.0, 20.0));

        // Switched off, locked: the pointer changes nothing.
        state.config.input.mouse.focus_follows_mouse = false;
        crate::input::pointer_motion(state, &pointer, over, 1);
        assert_eq!(state.focused, Some(order[1]));
        state.config.input.mouse.focus_follows_mouse = true;
        state.locked = true;
        state.focus_hovered();
        assert_eq!(state.focused, Some(order[1]));
        state.locked = false;

        crate::input::pointer_motion(state, &pointer, over, 2);
        assert_eq!(state.focused, Some(order[0]));
        let after: Vec<WindowId> = state.windows.iter().map(|entry| entry.id).collect();
        assert_eq!(after, order);
        // Empty space keeps the focus.
        crate::input::pointer_motion(state, &pointer, Point::from((5000.0, 5000.0)), 3);
        assert_eq!(state.focused, Some(order[0]));
    }

    #[test]
    fn pointer_focus_and_client_events_use_local_surface_coordinates() {
        use crate::input::{AxisInput, pointer_axis, pointer_button, pointer_motion};
        use crate::test_support::PointerEvent;
        use smithay::backend::input::{AxisSource, ButtonState, MouseButton};

        let mut server = TestServer::new();
        server.toplevel_buffered("term", "foot", 200, 150);
        server.state.apply_layout(area());
        let entry = &server.state.windows[0];
        let loc = entry.loc;
        let expected_surface = entry.window.wl_surface().unwrap().into_owned();
        let pos = Point::from((loc.x as f64 + 40.0, loc.y as f64 + 25.0));
        let (surface, origin) = server
            .state
            .pointer_focus(pos)
            .expect("surface under pointer");
        assert_eq!(surface.id(), expected_surface.id());
        assert_eq!(origin, Point::from((loc.x as f64, loc.y as f64)));

        let pointer = server.state.seat.get_pointer().expect("pointer");
        server.take_pointer_events();
        pointer_motion(&mut server.state, &pointer, pos, 1);
        server.pump_events();
        let events = server.take_pointer_events();
        assert!(
            events.iter().any(|event| matches!(
                event,
                PointerEvent::Enter { x, y }
                    if (*x - 40.0).abs() < 0.001 && (*y - 25.0).abs() < 0.001
            )),
            "expected enter at surface-local (40, 25), got {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, PointerEvent::Frame)),
            "enter must end with a pointer frame: {events:?}"
        );

        server.take_pointer_events();
        let next = Point::from((loc.x as f64 + 60.0, loc.y as f64 + 35.0));
        pointer_motion(&mut server.state, &pointer, next, 2);
        server.pump_events();
        let events = server.take_pointer_events();
        assert!(
            events.iter().any(|event| matches!(
                event,
                PointerEvent::Motion { x, y }
                    if (*x - 60.0).abs() < 0.001 && (*y - 35.0).abs() < 0.001
            )),
            "expected motion at surface-local (60, 35), got {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, PointerEvent::Frame)),
            "motion must end with a pointer frame: {events:?}"
        );

        server.take_pointer_events();
        pointer_button(
            &mut server.state,
            &pointer,
            Some(MouseButton::Left),
            0x110,
            ButtonState::Pressed,
            2,
        );
        server.pump_events();
        let events = server.take_pointer_events();
        assert!(
            events
                .iter()
                .any(|event| matches!(event, PointerEvent::Button { button: 0x110, .. })),
            "button press was not delivered: {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, PointerEvent::Frame)),
            "button press must end with a pointer frame: {events:?}"
        );

        server.take_pointer_events();
        pointer_axis(
            &mut server.state,
            &pointer,
            AxisInput {
                source: AxisSource::Wheel,
                amount_x: None,
                amount_y: Some(15.0),
                v120_x: None,
                v120_y: Some(120.0),
                time: 3,
            },
        );
        server.pump_events();
        let events = server.take_pointer_events();
        assert!(
            events.iter().any(
                |event| matches!(event, PointerEvent::Axis { value, .. } if (*value - 15.0).abs() < 0.001)
            ),
            "axis event was not delivered: {events:?}"
        );
    }

    #[test]
    fn workarea_change_auto_scales_tiled_and_floating_windows() {
        let mut server = TestServer::new();
        server.toplevel("term", "foot");
        let id = server.state.windows[0].id;
        server.state.update_workarea();
        let full = Rectangle::from_size(Size::from((1000, 800)));
        assert_eq!(server.state.windows[0].rect, full);

        // A bar mapping after the window shrinks the tiled area automatically.
        server.layer(120, 120, false);
        server.state.update_workarea();
        let zone = server.state.tiling_zone();
        assert_eq!(
            zone,
            Rectangle::new(Point::from((0, 120)), Size::from((1000, 680)))
        );
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        assert_eq!(entry.loc, Point::from((0, 120)));
        assert_eq!(entry.rect, zone);

        // Floating windows are centered in the bar-aware workarea.
        server.state.toggle_floating(zone);
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        assert_eq!(entry.rect.size, Size::from((800, 600)));
        assert_eq!(entry.loc, Point::from((100, 160)));

        // A taller bar shrinks the workarea below the floating size: the
        // window is scaled down (aspect ratio preserved) and clamped in.
        {
            let entry = server
                .state
                .windows
                .iter_mut()
                .find(|e| e.id == id)
                .unwrap();
            entry.loc = Point::from((40, 130));
            entry.rect = Rectangle::new(Point::from((40, 130)), Size::from((900, 700)));
        }
        server.destroy_last_layer();
        server.layer(150, 150, false);
        server.state.update_workarea();
        let zone = server.state.tiling_zone();
        assert_eq!(
            zone,
            Rectangle::new(Point::from((0, 150)), Size::from((1000, 650)))
        );
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        assert_eq!(entry.rect.size, Size::from((836, 650)));
        assert_eq!(entry.loc, Point::from((40, 150)));
        assert!(
            entry.rect.loc.x >= zone.loc.x
                && entry.rect.loc.y >= zone.loc.y
                && entry.rect.loc.x + entry.rect.size.w <= zone.loc.x + zone.size.w
                && entry.rect.loc.y + entry.rect.size.h <= zone.loc.y + zone.size.h
        );

        // Removing the bar gives the whole output back.
        server.destroy_last_layer();
        server.state.update_workarea();
        let zone = server.state.tiling_zone();
        assert_eq!(zone, full);
        // Toggling the floating window back to tiled fills the restored zone.
        server.state.toggle_floating(zone);
        server.state.update_workarea();
        assert_eq!(server.state.windows[0].rect, full);
    }

    #[test]
    fn xdg_activation_focuses_switches_workspace_and_restores_minimized() {
        use smithay::utils::user_data::UserDataMap;
        use std::sync::Arc;

        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        let id_b = ids[1];
        // Move B to workspace 1 and minimize it there.
        server.state.move_focused_to_workspace(1);
        server.state.set_window_states(
            id_b,
            WindowStates {
                minimized: true,
                ..WindowStates::default()
            },
        );
        let surface = server
            .state
            .windows
            .iter()
            .find(|entry| entry.id == id_b)
            .and_then(|entry| entry.window.wl_surface().map(Cow::into_owned))
            .expect("surface");
        let token = XdgActivationToken::from("test-activation-token".to_string());
        let data = XdgActivationTokenData {
            client_id: None,
            serial: None,
            app_id: None,
            surface: None,
            timestamp: std::time::Instant::now(),
            user_data: Arc::new(UserDataMap::new()),
        };
        server.state.request_activation(token, data, surface);
        assert_eq!(server.state.active_workspace, 1);
        assert_eq!(server.state.focused, Some(id_b));
        let entry = server
            .state
            .windows
            .iter()
            .find(|entry| entry.id == id_b)
            .unwrap();
        assert!(!entry.minimized);
    }

    #[test]
    fn layer_exclusive_zones_shrink_tiling_zone_and_keep_area_loc() {
        let mut server = TestServer::new();
        server.layer(30, 30, false); // top bar
        server.layer(40, 40, true); // bottom bar
        let zone = {
            let mut map = layer_map_for_output(&server.state.output);
            map.arrange();
            map.non_exclusive_zone()
        };
        assert_eq!(zone.loc, Point::from((0, 30)));
        assert_eq!(zone.size, Size::from((1000, 730)));

        server.toplevel("term", "foot");
        let id = server.state.windows[0].id;
        server.state.apply_layout(zone);
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        assert_eq!(entry.loc, zone.loc);
        assert_eq!(entry.rect, zone);

        // A tiled window requesting maximize keeps its tile (multiple
        // maximized tiled clients must not overlap each other).
        server.toplevel("term2", "foot");
        server.state.apply_layout(zone);
        let ids: Vec<WindowId> = server.state.windows.iter().map(|e| e.id).collect();
        for id in &ids {
            server.state.set_window_states(
                *id,
                WindowStates {
                    maximized: true,
                    fullscreen: false,
                    minimized: false,
                },
            );
        }
        server.state.apply_layout(zone);
        let r1 = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[0])
            .unwrap()
            .rect;
        let r2 = server
            .state
            .windows
            .iter()
            .find(|e| e.id == ids[1])
            .unwrap()
            .rect;
        assert_eq!(r1.loc.y, zone.loc.y);
        assert_eq!(r2.loc.y, zone.loc.y);
        assert_eq!(r1.size.h, zone.size.h);
        assert_eq!(r2.size.h, zone.size.h);
        assert_eq!(r1.size.w + r2.size.w, zone.size.w);
        assert!(r1.loc.x + r1.size.w <= r2.loc.x || r2.loc.x + r2.size.w <= r1.loc.x);

        // Fullscreen still covers the whole output.
        server.state.set_window_states(
            id,
            WindowStates {
                maximized: false,
                fullscreen: true,
                minimized: false,
            },
        );
        server.state.set_window_states(
            id,
            WindowStates {
                maximized: false,
                fullscreen: true,
                minimized: false,
            },
        );
        server.state.apply_layout(zone);
        let entry = server.state.windows.iter().find(|e| e.id == id).unwrap();
        assert_eq!(entry.rect.loc, Point::from((0, 0)));
        assert_eq!(entry.rect.size, Size::from((1000, 800)));
    }

    /// Size carried by the most recent configure of a toplevel.
    fn configured_size(server: &TestServer, index: usize) -> Option<Size<i32, Logical>> {
        server.state.windows[index]
            .window
            .toplevel()
            .unwrap()
            .with_pending_state(|state| state.size)
    }

    #[test]
    fn pointer_focus_honours_csd_window_geometry() {
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 220, 220);
        server.call(crate::test_support::Command::WindowGeometry {
            x: 10,
            y: 10,
            width: 200,
            height: 200,
        });
        server.state.windows[0].loc = Point::from((100, 100));
        // The renderer puts the geometry origin on the tile corner, i.e. the
        // buffer starts at (90, 90); input has to agree with it.
        let (_, origin) = server
            .state
            .pointer_focus(Point::from((100.0, 100.0)))
            .unwrap();
        assert_eq!(origin, Point::from((90.0, 90.0)));
    }

    #[test]
    fn windows_cannot_take_keyboard_focus_from_the_lock_screen() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.state.locked = true;
        let serial = server.state.next_serial();
        let keyboard = server.state.keyboard.clone();
        keyboard.set_focus(&mut server.state, None, serial);
        server.toplevel("B", "app-b");
        assert!(keyboard.current_focus().is_none());
    }

    #[test]
    fn fullscreen_covers_bars_and_neighbours() {
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 1000, 800);
        server.toplevel_buffered("B", "app-b", 500, 800);
        server.layer_buffered(40, false);
        server.state.update_workarea();
        let on_bar = Point::from((100.0, 10.0));
        assert!(server.state.layer_surface_at(on_bar).is_some());

        // Focused by hovering, so it is still below its neighbour.
        let id = server.state.windows[0].id;
        server.state.focus_in_place(0, 1.into());
        server.state.toggle_fullscreen();
        server.state.update_workarea();
        assert_eq!(server.state.windows.last().unwrap().id, id);
        assert!(server.state.layer_surface_at(on_bar).is_none());
        let index = server.state.window_at(on_bar).unwrap();
        assert_eq!(server.state.windows[index].id, id);

        server.state.toggle_fullscreen();
        assert!(server.state.layer_surface_at(on_bar).is_some());
    }

    #[test]
    fn pointer_focus_follows_the_scene_without_pointer_motion() {
        use crate::test_support::PointerEvent;
        let mut server = TestServer::new();
        server.toplevel_buffered("below", "app", 400, 400);
        server.toplevel_buffered("above", "app", 400, 400);
        for entry in &mut server.state.windows {
            entry.loc = Point::from((0, 0));
        }
        let pointer = server.state.seat.get_pointer().unwrap();
        let pos = Point::from((50.0, 60.0));
        crate::input::pointer_motion(&mut server.state, &pointer, pos, 1);
        server.state.refresh_pointer_focus();
        server.pump_events();
        server.take_pointer_events();

        // Nothing changed: no made-up events.
        server.state.refresh_pointer_focus();
        server.pump_events();
        assert_eq!(server.take_pointer_events(), []);

        server.destroy_last_toplevel();
        server.state.prune_dead();
        server.state.windows[0].loc = Point::from((0, 0));
        server.state.refresh_pointer_focus();
        server.pump_events();
        let events = server.take_pointer_events();
        assert!(
            events.contains(&PointerEvent::Enter { x: 50.0, y: 60.0 }),
            "scrolling would go nowhere: {events:?}"
        );
    }

    #[test]
    fn leaving_fullscreen_early_still_restores_the_tile_size() {
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 500, 800);
        server.toplevel_buffered("B", "app-b", 500, 800);
        server.state.apply_layout(area());
        let index = server.state.windows.len() - 1;
        let tile = server.state.windows[index].rect.size;
        assert_eq!(tile, Size::from((500, 800)));
        // The client is slow: its buffer keeps the tile size throughout.
        server.state.toggle_fullscreen();
        server.state.apply_layout(area());
        assert_eq!(configured_size(&server, index), Some(area().size));
        server.state.toggle_fullscreen();
        server.state.apply_layout(area());
        assert_eq!(configured_size(&server, index), Some(tile));
    }

    #[test]
    fn oversized_exclusive_zone_keeps_geometry_valid() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        server.toplevel("B", "app-b");
        server.layer(40, 5000, false);
        server.state.update_workarea();
        let zone = server.state.tiling_zone();
        assert!(zone.size.w > 0 && zone.size.h > 0, "{zone:?}");
        for index in 0..2 {
            // 0 would mean "pick your own size" to the client.
            let size = configured_size(&server, index).unwrap();
            assert!(size.w > 0 && size.h > 0, "{size:?}");
        }
        server.destroy_last_layer();
        server.state.update_workarea();
        assert_eq!(server.state.tiling_zone(), area());
    }

    #[test]
    fn shrinking_workspaces_keeps_minimized_windows_untiled() {
        let mut server = TestServer::new();
        server.toplevel("A", "app-a");
        let id = server.state.windows[0].id;
        server.state.move_focused_to_workspace(2);
        server.state.set_window_states(
            id,
            WindowStates {
                minimized: true,
                ..Default::default()
            },
        );
        server.state.set_workspace_count(1);
        assert_eq!(server.state.windows[0].workspace, 0);
        assert!(!server.state.layouts[0].contains(id));
    }

    #[test]
    fn popups_get_frame_callbacks_and_damage() {
        use std::sync::atomic::Ordering;
        let mut server = TestServer::new();
        server.toplevel_buffered("A", "app-a", 200, 200);
        server.call(crate::test_support::Command::Popup { grab: false });
        assert_eq!(server.frames_done.load(Ordering::SeqCst), 0);
        crate::render::finish_frame(&mut server.state, std::time::Instant::now());
        server.pump_events();
        assert_eq!(server.frames_done.load(Ordering::SeqCst), 1);
        assert!(!server.state.full_damage);
        server.call(crate::test_support::Command::DestroyLastPopup);
        assert!(server.state.full_damage, "stale popup stays on screen");
    }
}

// Macros used to delegate protocol handling to types in the app state.
delegate_xdg_shell!(Sora);
delegate_xdg_decoration!(Sora);
delegate_xwayland_shell!(Sora);
smithay::delegate_virtual_keyboard_manager!(Sora);
delegate_cursor_shape!(Sora);
delegate_xdg_activation!(Sora);
delegate_fractional_scale!(Sora);
delegate_viewporter!(Sora);
delegate_primary_selection!(Sora);
delegate_data_control!(Sora);
delegate_ext_data_control!(Sora);
delegate_layer_shell!(Sora);
delegate_foreign_toplevel_list!(Sora);
delegate_idle_inhibit!(Sora);
delegate_keyboard_shortcuts_inhibit!(Sora);
delegate_compositor!(Sora);
delegate_shm!(Sora);
delegate_seat!(Sora);
smithay::delegate_pointer_gestures!(Sora);
delegate_data_device!(Sora);
delegate_output!(Sora);

// zwlr-foreign-toplevel-management (wlroots-style taskbars) has no smithay
// delegate macro, so wire it up with wayland-server's generic ones.
smithay::reexports::wayland_server::delegate_global_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1: ()
] => crate::zwlr_toplevel::ZwlrToplevelState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1: ()
] => crate::zwlr_toplevel::ZwlrToplevelState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1: crate::zwlr_toplevel::ZwlrHandle
] => crate::zwlr_toplevel::ZwlrToplevelState);
smithay::reexports::wayland_server::delegate_global_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1: ()
] => crate::screencopy::ScreencopyState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1: ()
] => crate::screencopy::ScreencopyState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1: crate::screencopy::FrameUserData
] => crate::screencopy::ScreencopyState);
smithay::reexports::wayland_server::delegate_global_dispatch!(Sora: [
    smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notifier_v1::ExtIdleNotifierV1: ()
] => crate::idle_notify::IdleNotifyState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notifier_v1::ExtIdleNotifierV1: ()
] => crate::idle_notify::IdleNotifyState);
smithay::reexports::wayland_server::delegate_dispatch!(Sora: [
    smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notification_v1::ExtIdleNotificationV1: crate::idle_notify::IdleNotificationData
] => crate::idle_notify::IdleNotifyState);
