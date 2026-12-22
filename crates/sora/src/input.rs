//! Keyboard, pointer and keybind input handling.

use std::process::{Command, Stdio};

use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event as _, InputEvent, KeyState,
            KeyboardKeyEvent, MouseButton, PointerAxisEvent, PointerButtonEvent,
        },
        winit::WinitEvent,
    },
    input::{
        keyboard::ModifiersState,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    output::Mode,
    utils::{Logical, Physical, Point, Rectangle, Scale, Size},
};

use crate::{App, config, state::Sora};

/// Linux evdev keycode for Escape (dismisses popup grabs).
const KEY_ESC: u32 = 1;

/// Maps xkb's modifier state to the compositor's `config::MOD_*` bitmask.
fn mods_mask(mods: &ModifiersState) -> u8 {
    let mut mask = 0;
    if mods.logo {
        mask |= config::MOD_SUPER;
    }
    if mods.shift {
        mask |= config::MOD_SHIFT;
    }
    if mods.ctrl {
        mask |= config::MOD_CTRL;
    }
    if mods.alt {
        mask |= config::MOD_ALT;
    }
    mask
}

/// Handles a key press against the config keymap. Returns true if consumed.
fn handle_keybind(state: &mut Sora, code: u32, area: Rectangle<i32, Logical>) -> bool {
    if state.locked {
        return false;
    }
    let Some(bind) = state
        .config
        .binds
        .iter()
        .find(|bind| bind.key == code && config::mods_mask(&bind.mods) == state.held_mods)
    else {
        return false;
    };
    tracing::debug!(action = ?bind.action, "keybind matched");
    match bind.action.clone() {
        config::Action::Close => state.close_focused(),
        config::Action::ToggleFloating => state.toggle_floating(area),
        config::Action::ToggleMaximized => state.toggle_maximized(),
        config::Action::ToggleFullscreen => state.toggle_fullscreen(),
        config::Action::ToggleMinimized => state.toggle_minimized(),
        config::Action::Exit => state.should_exit = true,
        config::Action::Workspace(index) => {
            let serial = state.next_serial();
            state.switch_workspace(index, serial);
        }
        config::Action::MoveToWorkspace(index) => state.move_focused_to_workspace(index),
        config::Action::FocusNext | config::Action::FocusPrev => {
            let delta = if bind.action == config::Action::FocusNext {
                1
            } else {
                -1
            };
            let serial = state.next_serial();
            state.cycle_focus(delta, serial);
        }
        config::Action::SwapNext | config::Action::SwapPrev => {
            let delta = if bind.action == config::Action::SwapNext {
                1
            } else {
                -1
            };
            state.swap_focused(delta);
        }
        config::Action::Spawn(cmd) => spawn_command(&cmd, &state.wayland_display),
    }
    true
}

/// Spawns `cmd` through `sh -c`, pointed at sora's Wayland socket so the
/// child joins this compositor instead of the parent session's.
pub fn spawn_command(cmd: &str, wayland_display: &str) {
    match Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .env("WAYLAND_DISPLAY", wayland_display)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => tracing::info!(cmd, "spawned"),
        Err(err) => tracing::warn!(error = %err, cmd, "spawn failed"),
    }
}

/// Handles one winit backend event.
pub fn handle_winit_event(app: &mut App, event: WinitEvent) {
    match event {
        WinitEvent::Resized { .. } => {
            let output = app.state.output.clone();
            let scale = crate::render::output_scale(&app.state, &app.backend);
            let refresh = crate::render::output_refresh_mhz(&app.state);
            app.state.full_damage = true;
            app.state.layout_dirty = true;
            let size = app.backend.window_size();
            app.state.output_size = Size::from((
                (size.w as f64 / scale).round() as i32,
                (size.h as f64 / scale).round() as i32,
            ));
            output.change_current_state(
                Some(Mode { size, refresh }),
                None,
                Some(smithay::output::Scale::Fractional(scale)),
                None,
            );
            if app.state.locked {
                app.state.resize_lock_surfaces();
            }
        }
        WinitEvent::Focus(false) => {
            app.state.held_mods = 0;
            app.state
                .keyboard
                .clone()
                .set_modifier_state(ModifiersState::default());
            app.consumed_keys.clear();
        }
        WinitEvent::CloseRequested => {
            app.state.should_exit = true;
        }
        WinitEvent::Redraw => {
            app.state.full_damage = true;
        }
        WinitEvent::Input(InputEvent::PointerMotionAbsolute { event }) => {
            let scale = Scale::from(crate::render::output_scale(&app.state, &app.backend));
            let pos = Point::<f64, Physical>::from((event.x(), event.y()));
            let logical = pos.to_logical(scale);
            tracing::debug!(?logical, "pointer motion");
            let App { state, pointer, .. } = app;
            state.pointer_pos = logical;
            if let Some(grab) = state.drag.clone() {
                state.apply_drag(&grab, logical);
            } else {
                let focus = state.pointer_focus(logical);
                let location = focus.as_ref().map(|(_, local)| *local).unwrap_or(logical);
                let serial = state.next_serial();
                let time = event.time() as u32;
                pointer.motion(
                    state,
                    focus,
                    &MotionEvent {
                        location,
                        serial,
                        time,
                    },
                );
            }
        }
        WinitEvent::Input(InputEvent::PointerAxis { event }) => {
            let App { state, pointer, .. } = app;
            let time = event.time() as u32;
            let source = event.source();
            let natural = match source {
                AxisSource::Finger => state.config.input.touchpad.natural_scroll,
                _ => state.config.input.mouse.natural_scroll,
            };
            let invert = |value: f64| if natural { -value } else { value };
            let mut frame = AxisFrame::new(time).source(source);
            if let Some(x) = event.amount(Axis::Horizontal) {
                frame.axis.0 = invert(x);
            }
            if let Some(y) = event.amount(Axis::Vertical) {
                frame.axis.1 = invert(y);
            }
            let v120_x = event.amount_v120(Axis::Horizontal);
            let v120_y = event.amount_v120(Axis::Vertical);
            if v120_x.is_some() || v120_y.is_some() {
                let sign = if natural { -1.0 } else { 1.0 };
                frame.v120 = Some((
                    (v120_x.unwrap_or(0.0) * sign).round() as i32,
                    (v120_y.unwrap_or(0.0) * sign).round() as i32,
                ));
            }
            // Pixel scroll continues from line deltas; represent wheel deltas
            // as pixels so clients that only read `axis` still scroll.
            if source == AxisSource::Wheel && frame.axis == (0.0, 0.0) {
                let step = 15.0;
                frame.axis = (
                    frame.v120.map(|v| v.0 as f64).unwrap_or(0.0) / 120.0 * step,
                    frame.v120.map(|v| v.1 as f64).unwrap_or(0.0) / 120.0 * step,
                );
            }
            pointer.axis(state, frame);
            pointer.frame(state);
        }
        WinitEvent::Input(InputEvent::PointerButton { event }) => {
            let App { state, pointer, .. } = app;
            let serial = state.next_serial();
            let time = event.time() as u32;
            let mut swallow = false;
            let grab_active =
                !state.locked && state.popup_grab.as_ref().is_some_and(|g| !g.has_ended());
            let on_layer = if event.state() == ButtonState::Pressed {
                state.layer_surface_at(state.pointer_pos).is_some()
            } else {
                false
            };
            if event.state() == ButtonState::Pressed {
                if !swallow
                    && !grab_active
                    && !state.locked
                    && state.held_mods & config::MOD_ALT != 0
                    && !on_layer
                    && let Some(index) = state.window_at(state.pointer_pos)
                {
                    let id = state.windows[index].id;
                    state.focus_window(index, serial);
                    state.start_drag(
                        id,
                        event.button() == Some(MouseButton::Right),
                        state.pointer_pos,
                    );
                    swallow = state.drag.is_some();
                }
            } else if state.drag.is_some() {
                state.drag = None;
                swallow = true;
            }
            if !swallow {
                if !grab_active
                    && !state.locked
                    && event.state() == ButtonState::Pressed
                    && event.button() == Some(MouseButton::Left)
                {
                    if on_layer {
                        state.focus_layer_at(state.pointer_pos, serial);
                    } else if let Some(index) = state.window_at(state.pointer_pos) {
                        state.focus_window(index, serial);
                    }
                }
                let button_event = ButtonEvent {
                    serial,
                    time,
                    button: event.button_code(),
                    state: event.state(),
                };
                pointer.button(state, &button_event);
            }
        }
        WinitEvent::Input(InputEvent::Keyboard { event }) => {
            let keycode = event.key_code();
            let code: u32 = keycode.raw().saturating_sub(8);
            let pressed = event.state() == KeyState::Pressed;
            let factor = crate::render::output_scale(&app.state, &app.backend);
            let size = app.backend.window_size();
            let area = Rectangle::from_size(Size::from((
                (size.w as f64 / factor).round() as i32,
                (size.h as f64 / factor).round() as i32,
            )));
            let App {
                state,
                consumed_keys,
                ..
            } = app;
            let keyboard = state.keyboard.clone();
            let (consumed, mods_changed) = keyboard.input_intercept::<bool, _>(
                state,
                keycode,
                event.state(),
                |state, mods, _| {
                    state.held_mods = mods_mask(mods);
                    if pressed {
                        if code == KEY_ESC && !state.locked && state.dismiss_popup_grab() {
                            consumed_keys.insert(code);
                            return true;
                        }
                        tracing::debug!(code, held_mods = state.held_mods, "key press");
                        if handle_keybind(state, code, area) {
                            consumed_keys.insert(code);
                            return true;
                        }
                        false
                    } else {
                        consumed_keys.remove(&code)
                    }
                },
            );
            if consumed {
                return;
            }
            let serial = state.next_serial();
            let time = event.time() as u32;
            keyboard.input_forward(state, keycode, event.state(), serial, time, mods_changed);
        }
        _ => {}
    }
}
