//! Runs the animations: springs and beziers per animated value, window
//! motions, and the last pictures of things that are already gone.

use std::time::Duration;

use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::layer_map_for_output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, Rectangle, Size},
    wayland::shell::wlr_layer::Layer as WlrLayer,
};

use crate::{
    effects::{Animation, AnimationsConfig, Timing, bezier},
    layout::WindowId,
    render::{LayerSnapshot, WindowSnapshot},
    state::{Sora, WindowEntry},
};

/// One animated scalar. Retargeting a spring keeps the velocity, so an
/// interrupted animation bends instead of restarting.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub velocity: f64,
    timing: Timing,
    /// Where and how long ago a bezier started.
    from: f64,
    elapsed: f64,
    /// Distance from the target at which the spring counts as settled.
    epsilon: f64,
}

impl Spring {
    pub fn new(value: f64, target: f64, timing: Timing, epsilon: f64) -> Self {
        Self {
            value,
            target,
            velocity: 0.0,
            timing,
            from: value,
            elapsed: 0.0,
            epsilon,
        }
    }

    /// Visibility of something that appears. Without an animation it is
    /// there at once.
    pub fn appear(animation: &Animation) -> Self {
        let value = if animation.enabled { 0.0 } else { 1.0 };
        Self::new(value, 1.0, animation.timing(), 0.002)
    }

    /// Workspace switch, 0 to 1 output widths.
    pub fn workspace(animation: &Animation) -> Self {
        Self::new(0.0, 1.0, animation.timing(), 0.0002)
    }

    /// Joins the way at `value` instead of its beginning.
    pub fn start_at(&mut self, value: f64) {
        self.value = value.clamp(0.0, 1.0);
        self.from = self.value;
    }

    pub fn settled(&self) -> bool {
        self.value == self.target && self.velocity == 0.0
    }

    /// `head_for` for everybody else.
    pub fn turn(&mut self, target: f64, animation: &Animation) {
        self.head_for(target, animation);
    }

    /// Heads for `target`, or jumps there if `animation` is off.
    fn head_for(&mut self, target: f64, animation: &Animation) {
        if self.target != target {
            self.retarget(target, animation.timing());
        }
        if !animation.enabled {
            self.value = target;
            self.velocity = 0.0;
        }
    }

    fn retarget(&mut self, target: f64, timing: Timing) {
        self.target = target;
        self.timing = timing;
        self.from = self.value;
        self.elapsed = 0.0;
    }

    /// Advances the spring by `dt` seconds. Returns true while animating.
    pub fn step(&mut self, dt: f64) -> bool {
        if self.settled() {
            return false;
        }
        let done = match self.timing {
            Timing::Spring { omega, damping } => {
                self.step_spring(dt, omega, damping);
                (self.value - self.target).abs() < self.epsilon
                    && self.velocity.abs() < self.epsilon * omega
            }
            Timing::Bezier { points, seconds } => {
                self.elapsed += dt;
                let progress = bezier(points, (self.elapsed / seconds).min(1.0));
                let before = self.value;
                self.value = self.from + (self.target - self.from) * progress;
                if dt > 0.0 {
                    self.velocity = (self.value - before) / dt;
                }
                self.elapsed >= seconds
            }
        };
        if done {
            self.value = self.target;
            self.velocity = 0.0;
        }
        !done
    }

    /// Exact solution, so the curve does not depend on the frame rate.
    fn step_spring(&mut self, dt: f64, omega: f64, damping: f64) {
        let offset = self.value - self.target;
        let decay = (-damping * omega * dt).exp();
        if damping >= 1.0 {
            let slope = self.velocity + omega * offset;
            let offset = (offset + slope * dt) * decay;
            self.velocity = slope * decay - omega * offset;
            self.value = self.target + offset;
        } else {
            let wave = omega * (1.0 - damping * damping).sqrt();
            let (sin, cos) = (wave * dt).sin_cos();
            let slope = (self.velocity + damping * omega * offset) / wave;
            let pull = (damping * omega * self.velocity + omega * omega * offset) / wave;
            self.velocity = decay * (self.velocity * cos - pull * sin);
            self.value = self.target + decay * (offset * cos + slope * sin);
        }
    }
}

/// A window travelling to a new layout rect. Only the picture moves: input and
/// configures use the final rect at once.
#[derive(Debug, Clone)]
pub struct RectMotion {
    target: Rectangle<i32, Logical>,
    /// x, y, width, height.
    springs: [Spring; 4],
}

fn components(rect: Rectangle<i32, Logical>) -> [f64; 4] {
    [rect.loc.x, rect.loc.y, rect.size.w, rect.size.h].map(f64::from)
}

impl RectMotion {
    fn new(from: Rectangle<i32, Logical>, timing: Timing) -> Self {
        Self {
            target: from,
            springs: components(from).map(|value| Spring::new(value, value, timing, 0.1)),
        }
    }

    fn retarget(&mut self, target: Rectangle<i32, Logical>, timing: Timing) {
        self.target = target;
        for (spring, value) in self.springs.iter_mut().zip(components(target)) {
            if spring.target != value {
                spring.retarget(value, timing);
            }
        }
    }

    fn step(&mut self, dt: f64) -> bool {
        // No short circuit: every spring has to advance.
        self.springs
            .iter_mut()
            .fold(false, |moving, spring| spring.step(dt) | moving)
    }

    pub fn rect(&self) -> Rectangle<f64, Logical> {
        let [x, y, w, h] = [0, 1, 2, 3].map(|index| self.springs[index].value);
        Rectangle::new(Point::from((x, y)), Size::from((w.max(1.0), h.max(1.0))))
    }
}

/// Why a window is about to get a new rect, if not for a plain relayout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionKind {
    Fullscreen,
    Floating,
}

/// Animation state of a window besides its visibility and motion.
#[derive(Debug, Clone)]
pub struct WindowFx {
    /// How the window appears: opened, restored or shown as a special one.
    pub appear: Animation,
    pub next_motion: Option<MotionKind>,
    /// 0 = inactive border, 1 = active.
    focus: Spring,
    /// Darkness of an inactive window.
    dim: Spring,
    /// Runs from 1 to 0 when the window gets the focus.
    pulse: Spring,
}

impl WindowFx {
    pub fn new(config: &AnimationsConfig) -> Self {
        let rest = |animation: &Animation| Spring::new(0.0, 0.0, animation.timing(), 0.002);
        Self {
            appear: config.window_open,
            next_motion: None,
            focus: rest(&config.border),
            dim: rest(&config.dim),
            pulse: rest(&config.pulse),
        }
    }

    /// Share of the active border colour.
    pub fn border_mix(&self, focused: bool, config: &AnimationsConfig) -> f32 {
        if config.border.enabled {
            self.focus.value.clamp(0.0, 1.0) as f32
        } else if focused {
            1.0
        } else {
            0.0
        }
    }

    pub fn dim(&self) -> f32 {
        self.dim.value.clamp(0.0, 1.0) as f32
    }

    /// Extra scale of the focus pulse.
    pub fn pulse(&self, config: &AnimationsConfig) -> f64 {
        let progress = self.pulse.value.clamp(0.0, 1.0);
        1.0 + config.pulse.strength * 4.0 * progress * (1.0 - progress)
    }

    /// Targets of the focus and dim springs.
    fn targets(focused: bool, config: &AnimationsConfig) -> (f64, f64) {
        let dim = if config.dim.enabled && !focused {
            config.dim.strength
        } else {
            0.0
        };
        (if focused { 1.0 } else { 0.0 }, dim)
    }

    /// Follows the focus. Returns true if the picture changed.
    fn step(&mut self, dt: f64, focused: bool, can_pulse: bool, config: &AnimationsConfig) -> bool {
        let before = (self.focus.value, self.dim.value, self.pulse.value);
        let (focus, dim) = Self::targets(focused, config);
        if focus > self.focus.target && can_pulse && config.pulse.enabled {
            self.pulse = Spring::new(1.0, 0.0, config.pulse.timing(), 0.002);
        }
        self.focus.head_for(focus, &config.border);
        self.dim.head_for(dim, &config.dim);
        for spring in [&mut self.focus, &mut self.dim, &mut self.pulse] {
            spring.step(dt);
        }
        before != (self.focus.value, self.dim.value, self.pulse.value)
    }

    fn animating(&self, focused: bool, config: &AnimationsConfig) -> bool {
        (self.focus.target, self.dim.target) != Self::targets(focused, config)
            || [&self.focus, &self.dim, &self.pulse]
                .iter()
                .any(|spring| !spring.settled())
    }
}

impl WindowEntry {
    /// The running motion. Anything that places the window directly (a pointer
    /// drag, an X11 client) changes `rect` and thereby ends it.
    pub fn motion(&self) -> Option<&RectMotion> {
        self.motion
            .as_ref()
            .filter(|motion| motion.target == self.rect)
    }

    /// Animates the change from `old` to the current `rect`.
    pub fn animate_from(&mut self, old: Rectangle<i32, Logical>, config: &AnimationsConfig) {
        let animation = match self.fx.next_motion.take() {
            Some(MotionKind::Fullscreen) => &config.fullscreen,
            Some(MotionKind::Floating) => &config.floating,
            None => &config.window_move,
        };
        if old == self.rect {
            return;
        }
        let running = self.motion.take().filter(|motion| motion.target == old);
        // Nothing to animate before the first layout or the first buffer.
        if !animation.enabled || old.size.w <= 0 || old.size.h <= 0 || self.alpha.value <= 0.0 {
            return;
        }
        let timing = animation.timing();
        let mut motion = running.unwrap_or_else(|| RectMotion::new(old, timing));
        motion.retarget(self.rect, timing);
        self.motion = Some(motion);
    }

    /// Slow clients map long before they draw.
    pub fn drawn(&self) -> bool {
        let size = self.window.geometry().size;
        size.w > 0 && size.h > 0
    }

    /// Whether there is a picture worth showing. Some clients (kitty) first
    /// draw at a size of their own and jump to the one of the tile.
    pub fn ready(&self) -> bool {
        let (size, tile) = (self.window.geometry().size, self.rect.size);
        // Terminals may round to whole cells.
        let close = |a: i32, b: i32| (a - b).abs() <= 40;
        self.drawn()
            && (self.alpha.value > 0.0
                || self.floating
                || tile.w <= 0
                || (close(size.w, tile.w) && close(size.h, tile.h))
                || self.born.elapsed() >= PATIENCE)
    }

    fn appearing(&self) -> bool {
        !self.alpha.settled() && self.ready()
    }

    /// Whether the picture is still visibly on its way to a smaller size.
    pub fn shrinking(&self) -> bool {
        let Some(motion) = self.motion() else {
            return false;
        };
        let (now, size) = (motion.rect().size, self.rect.size);
        let drawn = self.window.geometry().size;
        drawn.w >= size.w
            && drawn.h >= size.h
            && (now.w - size.w as f64 > 3.0 || now.h - size.h as f64 > 3.0)
    }
}

/// The last picture of a window that is closed or hidden, disappearing.
pub struct ClosingWindow {
    pub id: WindowId,
    pub workspace: usize,
    pub snapshot: WindowSnapshot,
    pub progress: Spring,
    pub animation: Animation,
}

/// Visibility of a mapped top or overlay layer surface.
pub struct LayerFx {
    pub surface: WlSurface,
    pub progress: Spring,
    pub animation: Animation,
    /// False when a `[[layer_rule]]` leaves the movement to the program.
    pub animated: bool,
    pub snapshot: Option<LayerSnapshot>,
}

/// The last picture of an unmapped layer surface, disappearing.
pub struct ClosingLayer {
    pub snapshot: LayerSnapshot,
    pub progress: Spring,
    pub animation: Animation,
}

/// How long a new tile may take to draw its first picture at the right size.
const PATIENCE: Duration = Duration::from_millis(500);

fn disappear(from: f64, animation: &Animation) -> Spring {
    Spring::new(from, 0.0, animation.timing(), 0.005)
}

/// Advances a disappearing picture; false once it is gone. A bouncy spring
/// must not bring it back after it passed zero.
fn still_visible(progress: &mut Spring, dt: f64) -> bool {
    progress.step(dt) && progress.value > 0.0
}

impl Sora {
    /// A new tile has no picture yet, so moving the others would only make a
    /// hole.
    pub fn awaits_first_picture(&self) -> bool {
        self.config.animations.window_move.enabled
            && self.windows.iter().any(|entry| {
                entry.workspace == self.active_workspace
                    && !entry.floating
                    && !entry.minimized
                    && !entry.ready()
                    && entry.born.elapsed() < PATIENCE
            })
    }

    /// Keeps the picture of a removed window for its closing animation.
    pub fn animate_close(&mut self, mut entry: WindowEntry) {
        let animation = self.config.animations.window_close;
        if !entry.minimized {
            self.keep_picture(&mut entry, animation);
        }
    }

    fn keep_picture(&mut self, entry: &mut WindowEntry, animation: Animation) {
        let snapshot = entry.snapshot.take();
        if !animation.enabled
            || self.locked
            || entry.workspace != self.active_workspace
            || entry.utility
            // Menus and tooltips.
            || entry.override_redirect
        {
            return;
        }
        if let Some(snapshot) = snapshot {
            self.closing.push(ClosingWindow {
                id: entry.id,
                workspace: entry.workspace,
                snapshot,
                progress: disappear(entry.alpha.value, &animation),
                animation,
            });
        }
    }

    /// Animates a window that was just minimized (or hidden with the special
    /// workspace).
    pub fn animate_hide(&mut self, index: usize) {
        let animations = &self.config.animations;
        let animation = if self.windows[index].special.is_some() {
            animations.special
        } else {
            animations.minimize
        };
        // Out of the list for a moment, to borrow both.
        let mut entry = self.windows.remove(index);
        self.keep_picture(&mut entry, animation);
        self.windows.insert(index, entry);
    }

    /// Animates a window that was just restored.
    pub fn animate_show(&mut self, index: usize) {
        let animations = &self.config.animations;
        let entry = &mut self.windows[index];
        let animation = if entry.special.is_some() {
            animations.special
        } else {
            animations.restore
        };
        entry.fx.appear = animation;
        entry.alpha = Spring::appear(&animation);
        // Still on its way out: turn around instead of starting over.
        let id = entry.id;
        if let Some(at) = self.closing.iter().position(|closing| closing.id == id) {
            let closing = self.closing.remove(at);
            if animation.enabled {
                entry.alpha.start_at(closing.progress.value);
            }
        }
    }

    /// Notices mapped and unmapped layer surfaces. Background and bottom
    /// layers stay out of it: they are baked into the cached backdrop.
    fn track_layers(&mut self) {
        let animations = self.config.animations;
        let mapped: Vec<(WlSurface, bool)> = layer_map_for_output(&self.output)
            .layers()
            .filter(|layer| matches!(layer.layer(), WlrLayer::Top | WlrLayer::Overlay))
            .map(|layer| {
                let animated = self.config.animates_layer(layer.namespace());
                (layer.wl_surface().clone(), animated)
            })
            .filter(|(surface, _)| {
                with_renderer_surface_state(surface, |state| state.buffer().is_some())
                    .unwrap_or(false)
            })
            .collect();
        let gone: Vec<LayerFx> = self
            .layer_fx
            .extract_if(.., |fx| {
                !mapped.iter().any(|(surface, _)| *surface == fx.surface)
            })
            .collect();
        for fx in gone {
            if let Some(snapshot) = fx.snapshot
                && animations.layer_close.enabled
                && fx.animated
                && !self.locked
            {
                self.closing_layers.push(ClosingLayer {
                    snapshot,
                    progress: disappear(fx.progress.value, &animations.layer_close),
                    animation: animations.layer_close,
                });
            }
        }
        for (surface, animated) in mapped {
            if !self.layer_fx.iter().any(|fx| fx.surface == surface) {
                let mut animation = animations.layer_open;
                animation.enabled &= animated;
                self.layer_fx.push(LayerFx {
                    surface,
                    progress: Spring::appear(&animation),
                    animation,
                    animated,
                    snapshot: None,
                });
            }
        }
    }

    /// Advances all animations by `dt` seconds.
    pub fn step_animations(&mut self, dt: f64) {
        self.step_night(dt);
        let mut changed = self.step_switcher(dt);
        changed |= self.step_overview(dt);
        changed |= self.step_zoom(dt);
        let animations = self.config.animations;
        let focused = self.focused;
        for entry in &mut self.windows {
            if entry.appearing() {
                entry.alpha.step(dt);
                changed = true;
            }
            if let Some(mut motion) = entry.motion.take() {
                changed = true;
                if motion.target == entry.rect && motion.step(dt) {
                    entry.motion = Some(motion);
                }
            }
            if entry.late_configure && !entry.shrinking() {
                entry.late_configure = false;
                if let Some(toplevel) = entry.window.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
            // Menus never get the focus and must not look disabled.
            let active = focused == Some(entry.id) || entry.override_redirect;
            let can_pulse = !entry.fullscreen && entry.alpha.settled();
            changed |= entry.fx.step(dt, active, can_pulse, &animations);
        }
        if !self.closing.is_empty() {
            changed = true;
            let locked = self.locked;
            self.closing
                .retain_mut(|closing| !locked && still_visible(&mut closing.progress, dt));
        }
        self.full_damage |= changed;
        self.each_screen(|state| state.step_screen(dt));
    }

    /// The animations of one screen: its workspaces and panels.
    fn step_screen(&mut self, dt: f64) {
        let mut changed = false;
        if let Some(anim) = &mut self.ws_anim {
            changed = true;
            if !anim.held && !anim.spring.step(dt) {
                self.ws_anim = None;
            }
        }
        self.track_layers();
        for layer in &mut self.layer_fx {
            if !layer.progress.settled() {
                layer.progress.step(dt);
                changed = true;
            }
        }
        if !self.closing_layers.is_empty() {
            changed = true;
            let locked = self.locked;
            self.closing_layers
                .retain_mut(|closing| !locked && still_visible(&mut closing.progress, dt));
        }
        self.full_damage |= changed;
        if self.layout_held && !self.awaits_first_picture() {
            self.layout_dirty = true;
        }
    }

    /// True while another frame is needed without any outside event.
    pub fn animating(&self) -> bool {
        let animations = &self.config.animations;
        let moving = |held: bool, ws: &Option<_>, closing: &[ClosingLayer], fx: &[LayerFx]| {
            held || ws.is_some()
                || !closing.is_empty()
                || fx.iter().any(|layer| !layer.progress.settled())
        };
        moving(
            self.layout_held,
            &self.ws_anim,
            &self.closing_layers,
            &self.layer_fx,
        ) || (self.screens.iter()).any(|screen| {
            moving(
                screen.layout_held,
                &screen.ws_anim,
                &screen.closing_layers,
                &screen.layer_fx,
            )
        }) || self.night_fading()
            || self.zoom.as_ref().is_some_and(|zoom| !zoom.settled())
            || self.switcher.as_ref().is_some_and(|s| s.visibility() < 1.0)
            || (self.overview.as_ref()).is_some_and(|o| !o.zoom.settled() || !o.open())
            || !self.closing.is_empty()
            || self.windows.iter().any(|entry| {
                let active = self.focused == Some(entry.id) || entry.override_redirect;
                entry.motion.is_some()
                    // Also while it waits for the right size.
                    || (!entry.alpha.settled() && entry.drawn())
                    || entry.fx.animating(active, animations)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    const FRAME: f64 = 1.0 / 60.0;

    fn open() -> Spring {
        Spring::appear(&AnimationsConfig::default().window_open)
    }

    fn all_on(server: &mut TestServer) {
        let text = "[animations]\n[animations.minimize]\n[animations.restore]\n\
            [animations.special]\n[animations.layer_open]\n[animations.layer_close]\n\
            [animations.border]\n[animations.pulse]\n[animations.dim]\n";
        let doc = text.parse::<toml_edit::DocumentMut>().unwrap();
        server.state.config.animations =
            AnimationsConfig::parse(doc["animations"].as_table_like().unwrap());
    }

    fn settle(server: &mut TestServer) {
        for _ in 0..240 {
            server.state.step_animations(FRAME);
        }
        assert!(!server.state.animating());
    }

    #[test]
    fn bouncy_springs_overshoot_and_settle_at_any_frame_rate() {
        let timing = Timing::Spring {
            omega: 18.0,
            damping: 0.5,
        };
        let run = |dt: f64, steps: usize| {
            let mut spring = Spring::new(0.0, 1.0, timing, 0.002);
            let mut top: f64 = 0.0;
            for _ in 0..steps {
                spring.step(dt);
                top = top.max(spring.value);
            }
            (spring, top)
        };
        let (at_60, _) = run(1.0 / 60.0, 12);
        let (at_120, _) = run(1.0 / 120.0, 24);
        assert!((at_60.value - at_120.value).abs() < 1e-9);
        assert!((at_60.velocity - at_120.velocity).abs() < 1e-9);
        let (done, top) = run(1.0 / 120.0, 240);
        assert!(top > 1.1 && top < 1.3, "{top}");
        assert!(done.settled());
    }

    #[test]
    fn beziers_take_their_time_and_restart_from_where_they_are() {
        let timing = Timing::Bezier {
            points: [0.0, 0.0, 1.0, 1.0],
            seconds: 0.2,
        };
        let mut spring = Spring::new(0.0, 1.0, timing, 0.002);
        assert!(spring.step(0.1));
        assert!((spring.value - 0.5).abs() < 1e-3);
        spring.retarget(0.0, timing);
        assert!(spring.step(0.1));
        assert!((spring.value - 0.25).abs() < 1e-3);
        assert!(!spring.step(0.11));
        assert_eq!(spring.value, 0.0);
    }

    #[test]
    fn focus_blends_the_border_and_dims_the_rest() {
        let mut server = TestServer::new();
        all_on(&mut server);
        server.toplevel_buffered("a", "app", 200, 200);
        server.toplevel_buffered("b", "app", 200, 200);
        settle(&mut server);
        let animations = server.state.config.animations;
        let look = |server: &TestServer, index: usize| {
            let entry = &server.state.windows[index];
            let focused = server.state.focused == Some(entry.id);
            (entry.fx.border_mix(focused, &animations), entry.fx.dim())
        };
        assert_eq!(look(&server, 0), (0.0, 0.15));
        assert_eq!(look(&server, 1), (1.0, 0.0));

        let id = server.state.windows[0].id;
        server.state.focused = Some(id);
        assert!(server.state.animating());
        server.state.step_animations(FRAME);
        server.state.step_animations(FRAME);
        let (mix, dim) = look(&server, 0);
        assert!(mix > 0.0 && mix < 1.0 && dim > 0.0 && dim < 0.15);
        assert!(server.state.windows[0].fx.pulse(&animations) > 1.0);
        settle(&mut server);
        assert_eq!(look(&server, 0), (1.0, 0.0));
        assert_eq!(server.state.windows[0].fx.pulse(&animations), 1.0);
    }

    #[test]
    fn disabled_animations_are_instant() {
        let mut server = TestServer::new();
        let doc = "[animations]\nenabled = false"
            .parse::<toml_edit::DocumentMut>()
            .unwrap();
        server.state.config.animations =
            AnimationsConfig::parse(doc["animations"].as_table_like().unwrap());
        server.toplevel_buffered("a", "app", 200, 200);
        let area = Rectangle::from_size(Size::from((1000, 800)));
        server.state.apply_layout(area);
        assert_eq!(server.state.windows[0].alpha.value, 1.0);
        server
            .state
            .apply_layout(Rectangle::from_size(Size::from((500, 400))));
        assert!(server.state.windows[0].motion().is_none());
        server.state.step_animations(FRAME);
        assert!(!server.state.animating());
    }

    #[test]
    fn layers_appear_once_and_only_when_enabled() {
        let mut server = TestServer::new();
        all_on(&mut server);
        server.layer_buffered(30, false);
        server.state.step_animations(FRAME);
        assert_eq!(server.state.layer_fx.len(), 1);
        assert!(server.state.animating());
        settle(&mut server);
        assert_eq!(server.state.layer_fx.len(), 1);
        server.destroy_last_layer();
        settle(&mut server);
        assert!(server.state.layer_fx.is_empty());
    }

    #[test]
    fn a_layer_rule_leaves_the_movement_to_the_program() {
        let mut server = TestServer::new();
        all_on(&mut server);
        server.state.config.layer_rules = vec![crate::config::LayerRule {
            namespace: "*".into(),
            animate: Some(false),
        }];
        server.layer_buffered(30, false);
        server.state.step_animations(FRAME);
        assert_eq!(server.state.layer_fx.len(), 1);
        assert!(server.state.layer_fx[0].progress.settled());
        assert!(!server.state.layer_fx[0].animated);
        server.destroy_last_layer();
        server.state.step_animations(FRAME);
        assert!(server.state.closing_layers.is_empty());
    }

    #[test]
    fn spring_settles_without_overshoot() {
        let mut spring = open();
        let mut last = 0.0;
        let mut frames = 0;
        while spring.step(FRAME) {
            assert!(spring.value >= last && spring.value <= 1.0);
            last = spring.value;
            frames += 1;
            assert!(frames < 60, "too slow");
        }
        assert_eq!(spring.value, 1.0);
        assert!(!spring.step(FRAME));
        assert_eq!(spring.value, 1.0);
    }

    #[test]
    fn spring_does_not_depend_on_the_frame_rate() {
        let mut slow = open();
        let mut fast = open();
        for _ in 0..5 {
            slow.step(0.03);
        }
        for _ in 0..30 {
            fast.step(0.005);
        }
        assert!((slow.value - fast.value).abs() < 1e-9);
    }

    #[test]
    fn spring_starts_gently() {
        let mut spring = Spring::workspace(&AnimationsConfig::default().workspace);
        spring.step(FRAME);
        assert!(spring.value > 0.0 && spring.value < 0.05);
    }

    #[test]
    fn a_neighbour_glides_into_the_free_space() {
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 200, 200);
        server.toplevel_buffered("b", "app", 200, 200);
        let area = Rectangle::from_size(Size::from((1000, 800)));
        server.state.apply_layout(area);
        for _ in 0..120 {
            server.state.step_animations(FRAME);
        }
        assert!(!server.state.animating());
        let old = server.state.windows[0].rect;

        server.destroy_last_toplevel();
        server.state.prune_dead();
        server.state.apply_layout(area);
        let entry = &server.state.windows[0];
        assert_ne!(entry.rect, old);
        assert_eq!(entry.motion().unwrap().rect(), old.to_f64());
        server.state.step_animations(FRAME);
        let width = server.state.windows[0].motion().unwrap().rect().size.w;
        assert!(width > old.size.w as f64 && width < 1000.0);
        for _ in 0..120 {
            server.state.step_animations(FRAME);
        }
        assert!(server.state.windows[0].motion().is_none());
        assert!(!server.state.animating());
    }

    #[test]
    fn placing_a_window_directly_ends_its_motion() {
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 200, 200);
        let area = Rectangle::from_size(Size::from((1000, 800)));
        server.state.apply_layout(area);
        server.state.step_animations(FRAME);
        let small = Rectangle::from_size(Size::from((500, 400)));
        server.state.apply_layout(small);
        assert!(server.state.windows[0].motion().is_some());
        server.state.windows[0].rect.loc.x += 30;
        assert!(server.state.windows[0].motion().is_none());
        server.state.step_animations(FRAME);
        assert!(server.state.windows[0].motion.is_none());
    }

    #[test]
    fn tiles_wait_for_the_first_picture_of_a_new_one() {
        let area = Rectangle::from_size(Size::from((1000, 800)));
        let sent = |server: &TestServer| {
            let toplevel = server.state.windows[0].window.toplevel().unwrap();
            !toplevel.has_pending_changes()
        };
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 1000, 800);
        server.state.apply_layout(area);
        for _ in 0..120 {
            server.state.step_animations(FRAME);
        }
        let old = server.state.windows[0].rect;
        server.toplevel("slow", "app");
        server.state.apply_layout(area);
        assert_eq!(server.state.windows[0].rect, old);
        assert!(server.state.windows[1].rect.size.w < 600);
        assert!(server.state.layout_held && server.state.animating());

        // It never draws: go on without it.
        server.state.layout_dirty = false;
        server.state.windows[1].born -= PATIENCE;
        server.state.step_animations(FRAME);
        assert!(server.state.layout_dirty);
        server.state.apply_layout(area);
        assert!(!server.state.layout_held);
        assert!(server.state.windows[0].rect.size.w < old.size.w);

        // The client shrinks behind the moving edge, not before it.
        assert!(server.state.windows[0].late_configure && !sent(&server));
        for _ in 0..120 {
            server.state.step_animations(FRAME);
        }
        assert!(!server.state.windows[0].late_configure && sent(&server));
        assert!(!server.state.animating());
    }

    #[test]
    fn a_first_picture_of_the_wrong_size_is_not_shown() {
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 200, 200);
        server.state.windows[0].born = std::time::Instant::now();
        let area = Rectangle::from_size(Size::from((1000, 800)));
        server.state.apply_layout(area);
        server.state.step_animations(FRAME);
        assert_eq!(server.state.windows[0].alpha.value, 0.0);
        assert!(server.state.animating());
        // It is all this client has.
        server.state.windows[0].born -= PATIENCE;
        server.state.step_animations(FRAME);
        assert!(server.state.windows[0].alpha.value > 0.0);
    }

    #[test]
    fn fade_in_waits_for_the_first_buffer() {
        let mut server = TestServer::new();
        server.toplevel("slow", "app");
        server.state.step_animations(FRAME);
        assert_eq!(server.state.windows[0].alpha.value, 0.0);
        assert!(!server.state.animating());
    }
}
