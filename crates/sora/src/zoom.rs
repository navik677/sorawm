//! Magnifies the current screen around the pointer.
//!
//! What is under the pointer stays under it, so the pointer reaches everything and
//! no position has to be converted. Screenshots show the picture as it is.

use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Size};

use crate::{anim::Spring, state::Sora};

const MOST: f64 = 10.0;
/// How much one press of a key changes.
const STEP: f64 = 1.25;

/// The part of a picture of `size` that fills the screen.
pub fn part(
    size: Size<i32, Physical>,
    zoom: f64,
    at: Point<f64, Physical>,
) -> Rectangle<f64, Buffer> {
    let zoom = zoom.max(1.0);
    let hidden = 1.0 - 1.0 / zoom;
    let (w, h) = (size.w as f64, size.h as f64);
    Rectangle::new(
        Point::from((at.x.clamp(0.0, w) * hidden, at.y.clamp(0.0, h) * hidden)),
        Size::from((w / zoom, h / zoom)),
    )
}

impl Sora {
    /// 1 when nothing is magnified.
    pub fn zoom_level(&self) -> f64 {
        self.zoom.as_ref().map_or(1.0, |zoom| zoom.value)
    }

    pub fn set_zoom(&mut self, level: f64) {
        let level = if level.is_finite() {
            level.clamp(1.0, MOST)
        } else {
            1.0
        };
        let animation = self.config.animations.workspace;
        let still = || Spring::new(1.0, 1.0, animation.timing(), 0.001);
        let zoom = self.zoom.get_or_insert_with(still);
        zoom.turn(level, &animation);
        self.full_damage = true;
    }

    /// In: `true`. Counts from where a running zoom goes.
    pub fn zoom_step(&mut self, closer: bool) {
        let target = self.zoom.as_ref().map_or(1.0, |zoom| zoom.target);
        let next = if closer { target * STEP } else { target / STEP };
        // Many steps do not add up to exactly one.
        self.set_zoom(if next < 1.05 { 1.0 } else { next });
    }

    /// True while the picture changes.
    pub fn step_zoom(&mut self, dt: f64) -> bool {
        let Some(zoom) = &mut self.zoom else {
            return false;
        };
        let running = zoom.step(dt);
        if zoom.settled() && zoom.value <= 1.0 {
            self.zoom = None;
            return true;
        }
        running
    }

    /// What of the finished picture is shown; `None`: all of it.
    pub fn zoomed_part(&self, size: Size<i32, Physical>) -> Option<Rectangle<f64, Buffer>> {
        let level = self.zoom_level();
        let scale = self.output.current_scale().fractional_scale();
        let pos: Point<f64, Logical> = self.pointer_pos;
        (level > 1.0).then(|| part(size, level, pos.to_physical(scale)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    #[test]
    fn the_spot_under_the_pointer_stays_and_nothing_beyond_the_edge_shows() {
        let size = Size::from((1000, 800));
        let whole = Rectangle::from_size(Size::from((1000.0, 800.0)));
        for (x, y) in [(0.0, 0.0), (250.0, 700.0), (999.0, 799.0), (1000.0, 800.0)] {
            for zoom in [1.0, 1.25, 4.0, 10.0] {
                let shown = part(size, zoom, (x, y).into());
                assert!(whole.contains_rect(shown), "{shown:?}");
                let back = ((x - shown.loc.x) * zoom, (y - shown.loc.y) * zoom);
                assert!((back.0 - x).abs() < 1e-9 && (back.1 - y).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn keys_go_in_and_back_out_and_then_it_is_over() {
        let mut server = TestServer::new();
        let state = &mut server.state;
        for closer in [true, true, false, false] {
            state.zoom_step(closer);
            assert!(state.animating());
            for _ in 0..240 {
                state.step_animations(1.0 / 60.0);
            }
            assert!(!state.animating());
        }
        assert!(state.zoom.is_none());
        // Closer than allowed, further than whole, or no number at all.
        for (wanted, got) in [(99.0, MOST), (0.1, 1.0), (f64::NAN, 1.0)] {
            state.set_zoom(wanted);
            assert_eq!(state.zoom.as_ref().map(|zoom| zoom.target), Some(got));
        }
    }
}
