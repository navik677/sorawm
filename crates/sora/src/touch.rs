//! Touch screens: fingers go to the surface they came down on, and a tap
//! focuses what a click would focus.

use smithay::{
    backend::input::TouchSlot,
    input::touch::{DownEvent, MotionEvent, UpEvent},
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{Clock, Logical, Monotonic, Point, Size},
    wayland::seat::WaylandFocus,
};

use crate::state::Sora;

/// A finger cannot hit the outermost pixels, where panels hide their strips.
const EDGE_SLOP: f64 = 8.0;

impl Sora {
    /// The seat has a touch screen while one is plugged in; clients change
    /// their interface when they see one.
    pub fn touch_screens_changed(&mut self, added: bool) {
        self.touch_screens = if added {
            self.touch_screens + 1
        } else {
            self.touch_screens.saturating_sub(1)
        };
        self.update_touch();
    }

    /// Follows the plugged in screens and `[input.touch] enabled`.
    pub fn update_touch(&mut self) {
        let wanted = self.touch_screens > 0 && self.config.input.touch.enabled;
        match (self.seat.get_touch().is_some(), wanted) {
            (false, true) => {
                self.seat.add_touch();
            }
            (true, false) => {
                self.touch_cancel();
                self.seat.remove_touch();
            }
            _ => {}
        }
    }

    /// Where on the screen a finger is. `position` gives the place on a panel of
    /// the size it gets, as the panel sees itself: it does not know when it was
    /// turned.
    pub fn touch_position(
        &self,
        position: impl Fn(Size<i32, Logical>) -> Point<f64, Logical>,
    ) -> Point<f64, Logical> {
        let transform = self
            .config
            .input
            .touch
            .transform
            .unwrap_or_else(|| self.output.current_transform());
        let panel = transform.invert().transform_size(self.output_size);
        transform.transform_point_in(position(panel), &panel.to_f64())
    }

    fn touch_focus(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let snap = |value: f64, span: i32| {
            let last = (span - 1).max(0) as f64;
            if value < EDGE_SLOP {
                0.0
            } else if value > last - EDGE_SLOP {
                last
            } else {
                value
            }
        };
        let size = self.output_size;
        let edge = Point::from((snap(pos.x, size.w), snap(pos.y, size.h)));
        if !self.locked && edge != pos && self.layer_surface_at(pos).is_none() {
            // Moved along with the finger, so the tap is inside the strip.
            if let Some((surface, origin)) = self.layer_surface_at(edge) {
                return Some((surface, origin + (pos - edge)));
            }
        }
        self.pointer_focus(pos)
    }

    pub fn touch_down(&mut self, slot: TouchSlot, location: Point<f64, Logical>, time: u32) {
        self.mark_activity();
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        self.full_damage = true;
        self.pointer_hidden = true;
        if self.switcher.is_some() {
            self.switcher_click(location);
            return;
        }
        if self.overview_takes(location) {
            // One finger; the others only wait.
            if self.overview_touch.is_none() {
                self.overview_touch = Some((slot, location));
                self.overview_press(location);
            }
            return;
        }
        let serial = self.next_serial();
        let mut focus = self.touch_focus(location);
        let popup = self.popup_grab.as_ref().filter(|grab| !grab.has_ended());
        if !self.locked
            && let Some(grab) = popup
        {
            let owner = grab
                .current_grab()
                .and_then(|target| target.wl_surface().and_then(|surface| surface.client()));
            let hit = focus.as_ref().and_then(|(surface, _)| surface.client());
            // Like a click: outside of the program with the menu it only
            // closes the menu.
            if hit.is_none() || hit != owner {
                self.dismiss_popup_grab();
                focus = None;
            }
        } else if !self.locked && !touch.is_grabbed() {
            let surface = focus.as_ref().map(|(surface, _)| surface.clone());
            let on_layer =
                surface.is_some_and(|surface| self.focus_layer_surface(&surface, serial));
            if !on_layer
                && let Some(index) = self.window_at(location)
                && !self.windows[index].override_redirect
            {
                self.focus_window(index, serial);
            }
        }
        let event = DownEvent {
            slot,
            location,
            serial,
            time,
        };
        self.touch_points.insert(slot, location);
        touch.down(self, focus, &event);
    }

    pub fn touch_motion(&mut self, slot: TouchSlot, location: Point<f64, Logical>, time: u32) {
        self.mark_activity();
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        if let Some((finger, at)) = &mut self.overview_touch
            && *finger == slot
        {
            *at = location;
            self.overview_hover(location);
            return;
        }
        if let Some(point) = self.touch_points.get_mut(&slot) {
            *point = location;
        } else {
            // Cancelled while the finger was down.
            return;
        }
        let focus = self.touch_focus(location);
        let event = MotionEvent {
            slot,
            location,
            time,
        };
        touch.motion(self, focus, &event);
    }

    pub fn touch_up(&mut self, slot: TouchSlot, time: u32) {
        self.mark_activity();
        if let Some((_, at)) = self.overview_touch.take_if(|(finger, _)| *finger == slot) {
            self.overview_release(at);
            return;
        }
        if self.touch_points.remove(&slot).is_some()
            && let Some(touch) = self.seat.get_touch()
        {
            let serial = self.next_serial();
            touch.up(self, &UpEvent { slot, serial, time });
        }
    }

    pub fn touch_frame(&mut self) {
        if let Some(touch) = self.seat.get_touch() {
            touch.frame(self);
        }
    }

    pub fn touch_cancel(&mut self) {
        self.overview_touch = None;
        let points = std::mem::take(&mut self.touch_points);
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        // smithay skips fingers that have not moved since the last frame.
        for (slot, location) in points {
            let event = MotionEvent {
                slot,
                location,
                time: Clock::<Monotonic>::new().now().as_millis(),
            };
            touch.motion(self, None, &event);
        }
        touch.cancel(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Command, TestServer, TouchEvent};

    fn slot(id: u32) -> TouchSlot {
        Some(id).into()
    }

    fn tap(server: &mut TestServer, x: f64, y: f64) -> Vec<TouchEvent> {
        server.pump_events();
        server.take_touch_events();
        server.state.touch_down(slot(0), Point::from((x, y)), 1);
        server.state.touch_frame();
        server.state.touch_up(slot(0), 2);
        server.state.touch_frame();
        server.pump_events();
        server.take_touch_events()
    }

    /// Two windows side by side; `b` has the focus.
    fn two_windows() -> TestServer {
        let mut server = TestServer::new();
        server.state.touch_screens_changed(true);
        // The client asks for `wl_touch` when the seat has it.
        server.pump_events();
        server.toplevel_buffered("a", "app", 300, 300);
        server.toplevel_buffered("b", "app", 300, 300);
        server.state.windows[0].loc = Point::from((0, 0));
        server.state.windows[1].loc = Point::from((500, 0));
        server
    }

    #[test]
    fn a_tap_reaches_the_client_and_focuses_its_window() {
        let mut server = two_windows();
        let a = server.state.windows[0].id;
        assert_ne!(server.state.focused, Some(a));
        let events = tap(&mut server, 40.0, 25.0);
        assert_eq!(
            events,
            [
                TouchEvent::Down {
                    id: 0,
                    x: 40.0,
                    y: 25.0
                },
                TouchEvent::Frame,
                TouchEvent::Up { id: 0 },
                TouchEvent::Frame,
            ]
        );
        assert_eq!(server.state.focused, Some(a));
        assert!(server.state.pointer_hidden);
    }

    #[test]
    fn fingers_stay_with_the_surface_they_touched_first() {
        let mut server = two_windows();
        server.take_touch_events();
        server
            .state
            .touch_down(slot(0), Point::from((10.0, 10.0)), 1);
        let first = server.state.focused;
        server
            .state
            .touch_down(slot(1), Point::from((20.0, 30.0)), 1);
        server
            .state
            .touch_motion(slot(1), Point::from((600.0, 30.0)), 2);
        server.state.touch_frame();
        server.pump_events();
        let events = server.take_touch_events();
        assert!(
            events.contains(&TouchEvent::Down {
                id: 1,
                x: 20.0,
                y: 30.0
            }),
            "{events:?}"
        );
        assert!(
            events.contains(&TouchEvent::Motion {
                id: 1,
                x: 600.0,
                y: 30.0
            }),
            "{events:?}"
        );
        assert_eq!(server.state.focused, first);

        // Unplugged with fingers on it.
        server.state.touch_screens_changed(false);
        assert!(server.state.seat.get_touch().is_none());
        server.pump_events();
        assert!(server.take_touch_events().contains(&TouchEvent::Cancel));
    }

    #[test]
    fn a_turned_panel_still_hits_the_right_place() {
        use smithay::utils::Transform;
        let mut server = TestServer::new();
        server.state.output_size = Size::from((1200, 800));
        // A finger at a quarter of the panel's width and a tenth of its height.
        let mut place = |transform| {
            server.state.config.input.touch.transform = transform;
            let place = server
                .state
                .touch_position(|size| Point::from((size.w as f64 * 0.25, size.h as f64 * 0.1)));
            (place.x.round() as i32, place.y.round() as i32)
        };
        assert_eq!(place(None), (300, 80));
        assert_eq!(place(Some(Transform::_180)), (900, 720));
        assert_eq!(place(Some(Transform::_90)), (1080, 200));
        assert_eq!(place(Some(Transform::_270)), (120, 600));
        assert_eq!(place(Some(Transform::Flipped)), (900, 80));
    }

    #[test]
    fn the_touch_screen_can_be_switched_off() {
        let mut server = two_windows();
        server.state.config.input.touch.enabled = false;
        server.state.update_touch();
        assert!(server.state.seat.get_touch().is_none());
        assert_eq!(tap(&mut server, 40.0, 25.0), []);
        server.state.config.input.touch.enabled = true;
        server.state.update_touch();
        assert!(server.state.seat.get_touch().is_some());
    }

    #[test]
    fn locked_windows_get_no_touches_and_keep_their_focus() {
        let mut server = two_windows();
        let focused = server.state.focused;
        server.state.locked = true;
        assert_eq!(tap(&mut server, 40.0, 25.0), []);
        assert_eq!(server.state.focused, focused);
    }

    #[test]
    fn a_tap_near_the_edge_hits_a_thin_strip_there() {
        let mut server = TestServer::new();
        server.state.touch_screens_changed(true);
        server.pump_events();
        server.layer_buffered(2, false);
        let down = |events: Vec<TouchEvent>| match events.first() {
            Some(TouchEvent::Down { y, .. }) => Some(*y),
            _ => None,
        };
        assert_eq!(down(tap(&mut server, 500.0, 6.0)), Some(0.0));
        assert_eq!(down(tap(&mut server, 500.0, 1.0)), Some(1.0));
        assert_eq!(down(tap(&mut server, 500.0, 12.0)), None);
    }

    #[test]
    fn a_tap_outside_closes_a_menu_and_does_nothing_else() {
        let mut server = two_windows();
        server.call(Command::Popup { grab: true });
        assert!(server.state.popup_grab.is_some());
        let focused = server.state.focused;
        assert_eq!(tap(&mut server, 400.0, 600.0), []);
        assert!(server.state.popup_grab.is_none());
        assert_eq!(server.state.focused, focused);
    }
}
