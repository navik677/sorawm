//! Minimal animation engine: one critically damped spring per animated value.

use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::{
    render::WindowSnapshot,
    state::{Sora, WindowEntry},
};

/// Angular frequencies: a spring covers 99% of its way in about 6.6 / omega
/// seconds.
const OPEN: f64 = 18.0;
const CLOSE: f64 = 24.0;
const MOVE: f64 = 18.0;
const WORKSPACE: f64 = 16.0;

/// Windows grow from this fraction of their size when they open and shrink
/// back to it when they close.
const ZOOM_FROM: f64 = 0.9;

/// One animated scalar. Retargeting keeps the velocity, so an interrupted
/// animation bends instead of restarting.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub velocity: f64,
    omega: f64,
    /// Distance from the target at which the spring counts as settled.
    epsilon: f64,
}

impl Spring {
    fn new(value: f64, target: f64, omega: f64, epsilon: f64) -> Self {
        Self {
            value,
            target,
            velocity: 0.0,
            omega,
            epsilon,
        }
    }

    /// Fade-in of a new window, 0 to 1.
    pub fn open() -> Self {
        Self::new(0.0, 1.0, OPEN, 0.002)
    }

    /// Workspace slide, 0 to 1 output widths.
    pub fn workspace() -> Self {
        Self::new(0.0, 1.0, WORKSPACE, 0.0002)
    }

    /// Advances the spring by `dt` seconds. Returns true while animating.
    pub fn step(&mut self, dt: f64) -> bool {
        // Exact solution, so the curve does not depend on the frame rate.
        let offset = self.value - self.target;
        let slope = self.velocity + self.omega * offset;
        let decay = (-self.omega * dt).exp();
        let offset = (offset + slope * dt) * decay;
        self.velocity = slope * decay - self.omega * offset;
        self.value = self.target + offset;
        if offset.abs() < self.epsilon && self.velocity.abs() < self.epsilon * self.omega {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

/// Scale of a window that is `progress` (0..1) open.
pub fn zoom(progress: f64) -> f64 {
    ZOOM_FROM + (1.0 - ZOOM_FROM) * progress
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
    fn new(from: Rectangle<i32, Logical>) -> Self {
        Self {
            target: from,
            springs: components(from).map(|value| Spring::new(value, value, MOVE, 0.1)),
        }
    }

    fn retarget(&mut self, target: Rectangle<i32, Logical>) {
        self.target = target;
        for (spring, value) in self.springs.iter_mut().zip(components(target)) {
            spring.target = value;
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

impl WindowEntry {
    /// The running motion. Anything that places the window directly (a pointer
    /// drag, an X11 client) changes `rect` and thereby ends it.
    pub fn motion(&self) -> Option<&RectMotion> {
        self.motion
            .as_ref()
            .filter(|motion| motion.target == self.rect)
    }

    /// Animates the change from `old` to the current `rect`.
    pub fn animate_from(&mut self, old: Rectangle<i32, Logical>) {
        if old == self.rect {
            return;
        }
        let running = self.motion.take().filter(|motion| motion.target == old);
        // Nothing to animate before the first layout or the first buffer.
        if old.size.w <= 0 || old.size.h <= 0 || self.alpha.value <= 0.0 {
            return;
        }
        let mut motion = running.unwrap_or_else(|| RectMotion::new(old));
        motion.retarget(self.rect);
        self.motion = Some(motion);
    }
}

/// The last picture of a window that is gone, fading out.
pub struct ClosingWindow {
    pub workspace: usize,
    pub snapshot: WindowSnapshot,
    pub progress: Spring,
}

impl Sora {
    /// Keeps the picture of a removed window for its closing animation.
    pub fn animate_close(&mut self, entry: WindowEntry) {
        if self.locked
            || entry.workspace != self.active_workspace
            || entry.minimized
            || entry.utility
            // Menus and tooltips.
            || entry.override_redirect
        {
            return;
        }
        if let Some(snapshot) = entry.snapshot {
            self.closing.push(ClosingWindow {
                workspace: entry.workspace,
                snapshot,
                progress: Spring::new(entry.alpha.value, 0.0, CLOSE, 0.005),
            });
        }
    }

    /// Advances all animations by `dt` seconds.
    pub fn step_animations(&mut self, dt: f64) {
        let mut changed = false;
        for entry in &mut self.windows {
            // Slow clients map long before they draw; the fade-in waits for
            // their first buffer.
            let size = entry.window.geometry().size;
            if entry.alpha.value != entry.alpha.target && size.w > 0 && size.h > 0 {
                entry.alpha.step(dt);
                changed = true;
            }
            if let Some(mut motion) = entry.motion.take() {
                changed = true;
                if motion.target == entry.rect && motion.step(dt) {
                    entry.motion = Some(motion);
                }
            }
        }
        if let Some(anim) = &mut self.ws_anim {
            changed = true;
            if !anim.spring.step(dt) {
                self.ws_anim = None;
            }
        }
        if !self.closing.is_empty() {
            changed = true;
            let locked = self.locked;
            self.closing
                .retain_mut(|closing| !locked && closing.progress.step(dt));
        }
        self.full_damage |= changed;
    }

    /// True while another frame is needed without any outside event.
    pub fn animating(&self) -> bool {
        self.ws_anim.is_some()
            || !self.closing.is_empty()
            || self.windows.iter().any(|entry| {
                let size = entry.window.geometry().size;
                entry.motion.is_some()
                    || (entry.alpha.value != entry.alpha.target && size.w > 0 && size.h > 0)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    const FRAME: f64 = 1.0 / 60.0;

    #[test]
    fn spring_settles_without_overshoot() {
        let mut spring = Spring::open();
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
        let mut slow = Spring::open();
        let mut fast = Spring::open();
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
        let mut spring = Spring::workspace();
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
    fn fade_in_waits_for_the_first_buffer() {
        let mut server = TestServer::new();
        server.toplevel("slow", "app");
        server.state.step_animations(FRAME);
        assert_eq!(server.state.windows[0].alpha.value, 0.0);
        assert!(!server.state.animating());
    }
}
