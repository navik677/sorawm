//! Minimal animation engine: a damped spring per animated value.

/// One animated scalar driven by a damped spring.
#[derive(Debug, Clone)]
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub velocity: f64,
}

/// Spring tuning: higher stiffness snaps faster, damping avoids oscillation.
const STIFFNESS: f64 = 180.0;
const DAMPING: f64 = 26.0;
/// Below this delta the spring is considered settled.
const EPSILON: f64 = 0.001;

impl Spring {
    pub fn new(value: f64) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
        }
    }

    /// Advances the spring by `dt` seconds. Returns true while animating.
    pub fn step(&mut self, dt: f64) -> bool {
        let delta = self.target - self.value;
        if delta.abs() < EPSILON && self.velocity.abs() < EPSILON {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        // Semi-implicit Euler; dt is clamped by the caller.
        let accel = STIFFNESS * delta - DAMPING * self.velocity;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;
        true
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target() {
        let mut spring = Spring::new(0.0);
        spring.set_target(1.0);
        let mut frames = 0;
        while spring.step(1.0 / 60.0) && frames < 600 {
            frames += 1;
        }
        assert!((spring.value - 1.0).abs() < 0.01);
        // One more step must report settled and leave the value alone.
        assert!(!spring.step(1.0 / 60.0));
    }

    #[test]
    fn settled_spring_does_not_move() {
        let mut spring = Spring::new(1.0);
        spring.set_target(1.0);
        assert!(!spring.step(1.0 / 60.0));
        assert_eq!(spring.value, 1.0);
    }
}
