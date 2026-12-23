//! Touchpad gestures: three fingers sideways move the workspaces along, up opens
//! the overview, and a pinch starts a command. Everything else goes to the window.

use smithay::input::pointer::{
    GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent,
    GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
};

use crate::{input::spawn_command, state::Sora};

/// Way of the fingers for a whole workspace or the whole overview.
const DISTANCE: f64 = 400.0;
/// The direction is decided after this.
const START: f64 = 12.0;
/// Let go behind this part of the way, it goes on by itself.
const ENOUGH: f64 = 0.35;
/// So does a flick: parts of the way per second.
const FLICK: f64 = 1.2;
/// How far a pinch must close.
const PINCHED: f64 = 0.75;

/// What sora itself does with the fingers on the touchpad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Too short to tell.
    Swipe {
        x: f64,
        y: f64,
    },
    Workspace {
        /// Where it began.
        from: usize,
        way: f64,
        speed: f64,
        time: u32,
    },
    Overview {
        /// Zoom at the beginning.
        from: f64,
        way: f64,
        speed: f64,
        time: u32,
    },
    Pinch {
        scale: f64,
    },
}

/// Smoothed speed in ways per second.
fn speed(old: f64, delta: f64, ms: u32) -> f64 {
    let now = delta / (ms.clamp(1, 200) as f64 / 1000.0);
    old * 0.6 + now * 0.4
}

impl Sora {
    pub fn swipe_begin(&mut self, event: &GestureSwipeBeginEvent) {
        self.mark_activity();
        self.gesture = None;
        let touchpad = &self.config.input.touchpad;
        if touchpad.gestures && event.fingers == touchpad.swipe_fingers && !self.locked {
            self.switcher_cancel();
            self.end_drag();
            self.gesture = Some(Gesture::Swipe { x: 0.0, y: 0.0 });
        } else if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_swipe_begin(self, event);
        }
    }

    pub fn swipe_update(&mut self, event: &GestureSwipeUpdateEvent) {
        self.mark_activity();
        let (dx, dy) = (event.delta.x, event.delta.y);
        match &mut self.gesture {
            None => {
                if let Some(pointer) = self.seat.get_pointer() {
                    pointer.gesture_swipe_update(self, event);
                }
            }
            Some(Gesture::Swipe { x, y }) => {
                *x += dx;
                *y += dy;
                if x.hypot(*y) < START {
                    return;
                }
                let sideways = x.abs() > y.abs();
                let time = event.time;
                let overview = (self.overview.as_ref()).is_some_and(|overview| overview.open());
                self.gesture = Some(if sideways && !overview {
                    Gesture::Workspace {
                        from: self.active_workspace,
                        way: 0.0,
                        speed: 0.0,
                        time,
                    }
                } else {
                    Gesture::Overview {
                        from: if overview { 1.0 } else { 0.0 },
                        way: 0.0,
                        speed: 0.0,
                        time,
                    }
                });
            }
            Some(Gesture::Workspace {
                from,
                way,
                speed: fast,
                time,
            }) => {
                // The picture follows the fingers: to the left is the next one.
                let delta = -dx / DISTANCE;
                *way = (*way + delta).clamp(-1.0, 1.0);
                *fast = speed(*fast, delta, event.time.wrapping_sub(*time));
                *time = event.time;
                let (from, way) = (*from, *way);
                self.pull_workspace(from, way);
            }
            Some(Gesture::Overview {
                from,
                way,
                speed: fast,
                time,
            }) => {
                let delta = -dy / DISTANCE;
                *way += delta;
                *fast = speed(*fast, delta, event.time.wrapping_sub(*time));
                *time = event.time;
                let at = (*from + *way).clamp(0.0, 1.0);
                self.pull_overview(at);
            }
            Some(Gesture::Pinch { .. }) => {}
        }
    }

    pub fn swipe_end(&mut self, event: &GestureSwipeEndEvent) {
        self.mark_activity();
        match self.gesture.take() {
            None => {
                if let Some(pointer) = self.seat.get_pointer() {
                    pointer.gesture_swipe_end(self, event);
                }
            }
            Some(Gesture::Workspace {
                from, way, speed, ..
            }) => {
                let goes = way.abs() > ENOUGH && speed * way.signum() > -FLICK
                    || speed * way.signum() > FLICK;
                let goes = goes && !event.cancelled;
                if !goes && self.active_workspace != from {
                    // Turns around where it is.
                    let serial = self.next_serial();
                    self.switch_workspace(from, serial);
                }
                if let Some(anim) = &mut self.ws_anim {
                    anim.held = false;
                }
                if goes && self.active_workspace == from {
                    // Without an animation there was nothing to follow.
                    self.switch_workspace_by(from, way);
                }
            }
            Some(Gesture::Overview {
                from, way, speed, ..
            }) => {
                let at = from + way;
                let open = if event.cancelled {
                    from > 0.5
                } else if speed.abs() > FLICK {
                    speed > 0.0
                } else {
                    at > if from > 0.5 { 1.0 - ENOUGH } else { ENOUGH }
                };
                self.release_overview(open);
            }
            Some(Gesture::Swipe { .. } | Gesture::Pinch { .. }) => {}
        }
    }

    fn switch_workspace_by(&mut self, from: usize, way: f64) {
        let next = if way > 0.0 {
            Some(from + 1)
        } else {
            from.checked_sub(1)
        };
        if let Some(next) = next {
            let serial = self.next_serial();
            // Does nothing behind the last one.
            self.switch_workspace(next, serial);
        }
    }

    /// Shows the neighbour of `from` as far as the fingers have pulled it in.
    fn pull_workspace(&mut self, from: usize, way: f64) {
        if !self.config.animations.workspace.enabled {
            return;
        }
        let next = if way > 0.0 {
            Some(from + 1).filter(|next| *next < self.layouts.len())
        } else {
            from.checked_sub(1)
        };
        // What another screen shows cannot be pulled in here.
        let next = next.filter(|next| self.elsewhere(*next).is_none());
        let wanted = next.filter(|_| way.abs() > 0.01).unwrap_or(from);
        if self.active_workspace != wanted {
            let serial = self.next_serial();
            if self.active_workspace != from {
                self.switch_workspace(from, serial);
            }
            // Not from the other neighbour.
            self.ws_anim = None;
            self.switch_workspace(wanted, serial);
            if wanted == from {
                self.ws_anim = None;
            }
        }
        if let Some(anim) = &mut self.ws_anim {
            anim.held = true;
            anim.spring.start_at(way.abs());
        }
        self.full_damage = true;
    }

    pub fn pinch_begin(&mut self, event: &GesturePinchBeginEvent) {
        self.mark_activity();
        self.gesture = None;
        let touchpad = &self.config.input.touchpad;
        // Two fingers zoom in programs.
        if touchpad.gestures && !touchpad.pinch.is_empty() && event.fingers >= 3 && !self.locked {
            self.gesture = Some(Gesture::Pinch { scale: 1.0 });
        } else if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_pinch_begin(self, event);
        }
    }

    pub fn pinch_update(&mut self, event: &GesturePinchUpdateEvent) {
        self.mark_activity();
        if let Some(Gesture::Pinch { scale }) = &mut self.gesture {
            *scale = event.scale;
        } else if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_pinch_update(self, event);
        }
    }

    pub fn pinch_end(&mut self, event: &GesturePinchEndEvent) {
        self.mark_activity();
        if let Some(Gesture::Pinch { scale }) = self.gesture.take() {
            if scale < PINCHED && !event.cancelled && !self.locked {
                let command = self.config.input.touchpad.pinch.clone();
                spawn_command(&command, &self.wayland_display, self.x_display);
            }
        } else if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_pinch_end(self, event);
        }
    }

    pub fn hold_begin(&mut self, event: &GestureHoldBeginEvent) {
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_hold_begin(self, event);
        }
    }

    pub fn hold_end(&mut self, event: &GestureHoldEndEvent) {
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.gesture_hold_end(self, event);
        }
    }

    /// Locking takes the fingers away.
    pub fn cancel_gesture(&mut self) {
        self.gesture = None;
        if let Some(anim) = &mut self.ws_anim {
            anim.held = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;
    use smithay::utils::{Point, SERIAL_COUNTER};

    /// Moves `fingers` in ten steps of `ms` and lets go.
    fn swipe(server: &mut TestServer, fingers: u32, x: f64, y: f64, ms: u32) {
        begin(server, fingers, x, y, ms);
        let event = GestureSwipeEndEvent {
            serial: SERIAL_COUNTER.next_serial(),
            time: ms * 11,
            cancelled: false,
        };
        server.state.swipe_end(&event);
    }

    fn begin(server: &mut TestServer, fingers: u32, x: f64, y: f64, ms: u32) {
        server.state.swipe_begin(&GestureSwipeBeginEvent {
            serial: SERIAL_COUNTER.next_serial(),
            time: 0,
            fingers,
        });
        for step in 1..=10 {
            server.state.swipe_update(&GestureSwipeUpdateEvent {
                time: step * ms,
                delta: Point::from((x / 10.0, y / 10.0)),
            });
            server.state.step_animations(0.01);
        }
    }

    fn settle(server: &mut TestServer) {
        for _ in 0..300 {
            server.state.step_animations(1.0 / 60.0);
        }
    }

    #[test]
    fn workspaces_follow_the_fingers() {
        let mut server = TestServer::new();
        begin(&mut server, 3, -200.0, 0.0, 50);
        let anim = server.state.ws_anim.as_ref().unwrap();
        // The first step only decides the direction.
        assert!(
            (anim.spring.value - 0.45).abs() < 0.01,
            "{}",
            anim.spring.value
        );
        assert_eq!((anim.prev, server.state.active_workspace), (0, 1));
        server.state.cancel_gesture();
        settle(&mut server);
        assert!(server.state.ws_anim.is_none());
    }

    #[test]
    fn far_or_fast_is_enough_and_the_ends_hold() {
        let mut server = TestServer::new();
        // Slow and short: back again.
        swipe(&mut server, 3, -120.0, 0.0, 100);
        assert_eq!(server.state.active_workspace, 0);
        swipe(&mut server, 3, -120.0, 0.0, 8);
        assert_eq!(server.state.active_workspace, 1);
        swipe(&mut server, 3, -300.0, 0.0, 100);
        assert_eq!(server.state.active_workspace, 2);
        for _ in 0..4 {
            swipe(&mut server, 3, 300.0, 0.0, 30);
        }
        assert_eq!(server.state.active_workspace, 0);
        for _ in 0..20 {
            swipe(&mut server, 3, -300.0, 0.0, 30);
        }
        assert_eq!(
            server.state.active_workspace,
            server.state.layouts.len() - 1
        );
        settle(&mut server);
        assert!(!server.state.animating());
        // Other numbers of fingers belong to the programs.
        swipe(&mut server, 4, 300.0, 0.0, 30);
        assert_eq!(
            server.state.active_workspace,
            server.state.layouts.len() - 1
        );
        // Without an animation it switches when the fingers are gone.
        server.state.config.animations.workspace.enabled = false;
        swipe(&mut server, 3, 300.0, 0.0, 30);
        assert_eq!(
            server.state.active_workspace,
            server.state.layouts.len() - 2
        );
    }

    #[test]
    fn up_opens_the_overview_and_down_closes_it() {
        let mut server = TestServer::new();
        begin(&mut server, 3, 0.0, -200.0, 50);
        let zoom = server.state.overview.as_ref().unwrap().zoom.value;
        assert!((zoom - 0.45).abs() < 0.01, "{zoom}");
        swipe(&mut server, 3, 0.0, -300.0, 50);
        settle(&mut server);
        assert_eq!(server.state.overview.as_ref().unwrap().zoom.value, 1.0);
        swipe(&mut server, 3, 0.0, 300.0, 50);
        settle(&mut server);
        assert!(server.state.overview.is_none());
        // Too short.
        swipe(&mut server, 3, 0.0, -80.0, 100);
        settle(&mut server);
        assert!(server.state.overview.is_none());
        // Down without an overview is nothing.
        swipe(&mut server, 3, 0.0, 300.0, 50);
        assert!(server.state.overview.is_none());
        server.state.locked = true;
        swipe(&mut server, 3, 0.0, -300.0, 50);
        assert!(server.state.overview.is_none());
    }
}
