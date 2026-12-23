//! Keyboard, pointer and keybind input handling (shared by winit and DRM).

use std::{
    collections::HashSet,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event as _,
            GestureBeginEvent as _, GestureEndEvent as _, GesturePinchUpdateEvent as _,
            GestureSwipeUpdateEvent as _, InputEvent, KeyState, KeyboardKeyEvent, MouseButton,
            PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, TouchEvent as _,
        },
        libinput::LibinputInputBackend,
        winit::WinitEvent,
    },
    input::{
        keyboard::{Keycode, ModifiersState},
        pointer::{self, AxisFrame, ButtonEvent, MotionEvent, PointerHandle},
    },
    output::Mode,
    reexports::input::DeviceCapability,
    utils::{Physical, Point, Scale, Size},
};

use crate::{App, config, state::Sora};

/// Linux evdev keycode for Escape (dismisses popup grabs).
const KEY_ESC: u32 = 1;
/// Linux evdev keycode for L (built-in ctrl+alt+l locker restart).
const KEY_L: u32 = 38;
/// `ISO_Next_Group`, `ISO_Prev_Group`, `ISO_First_Group`, `ISO_Last_Group`.
const GROUP_KEYSYMS: [u32; 4] = [0xfe08, 0xfe0a, 0xfe0c, 0xfe0e];
/// Shift, ctrl, alt and super, left and right.
const MODIFIER_KEYS: [u32; 8] = [42, 54, 29, 97, 56, 100, 125, 126];
/// Minimum time between two scroll-wheel binds.
const WHEEL_BIND_INTERVAL: Duration = Duration::from_millis(300);
/// `XF86Switch_VT_1`..`XF86Switch_VT_12` keysyms.
const SWITCH_VT: std::ops::RangeInclusive<u32> = 0x1008_fe01..=0x1008_fe0c;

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

fn arm_repeat(state: &mut Sora, bind: &config::Bind) {
    let keyboard = &state.config.input.keyboard;
    if bind.repeat && bind.key < config::WHEEL_UP && keyboard.repeat_rate > 0 {
        let delay = Duration::from_millis(keyboard.repeat_delay.max(1) as u64);
        state.key_repeat = Some((bind.key, Instant::now() + delay));
    }
}

fn start_locker(state: &mut Sora) {
    if let Err(reason) = state.start_locker() {
        tracing::warn!(reason, "locker not started");
    }
}

/// Modifier printed on a key that can double as a layout switch.
fn group_key_modifier(code: u32) -> u8 {
    match code {
        42 | 54 => config::MOD_SHIFT,
        56 | 100 => config::MOD_ALT,
        29 | 97 => config::MOD_CTRL,
        _ => 0,
    }
}

/// Modifier bit as configured, with `super` replaced while nested.
fn effective_mods(state: &Sora, mods: &[config::Modifier]) -> u8 {
    let mask = config::mods_mask(mods);
    match state.config.nested_modifier {
        Some(modifier) if state.nested && mask & config::MOD_SUPER != 0 => {
            (mask & !config::MOD_SUPER) | config::mods_mask(&[modifier])
        }
        _ => mask,
    }
}

fn find_bind(state: &Sora, code: u32) -> Option<config::Bind> {
    state
        .config
        .binds
        .iter()
        .find(|bind| bind.key == code && effective_mods(state, &bind.mods) == state.held_mods)
        .cloned()
}

/// Fires a held `repeat = true` bind again when its time has come.
pub fn tick_key_repeat(state: &mut Sora) {
    let now = Instant::now();
    let Some((code, _)) = state.key_repeat.take_if(|(_, next)| *next <= now) else {
        return;
    };
    // Releasing a modifier ends the repeat: the bind no longer matches.
    handle_keybind(state, code);
    let rate = state.config.input.keyboard.repeat_rate;
    if let Some((_, next)) = &mut state.key_repeat {
        *next = now + Duration::from_millis(1000 / rate.max(1) as u64);
    }
}

/// Handles a key press against the config keymap. Returns true if consumed.
fn handle_keybind(state: &mut Sora, code: u32) -> bool {
    let bind = find_bind(state, code);
    if state.locked {
        // Volume, brightness and the like, if the user opted in.
        if let Some(bind) = &bind
            && bind.locked
            && let config::Action::Spawn(command) = &bind.action
        {
            spawn_command(command, &state.wayland_display, state.x_display);
            arm_repeat(state, bind);
            return true;
        }
        // The only other thing the keyboard can do without a locker is start one.
        // ctrl+alt+l always works, whatever `[[bind]]` says.
        let wants_lock = (code == KEY_L && state.held_mods == config::MOD_CTRL | config::MOD_ALT)
            || bind
                .as_ref()
                .is_some_and(|bind| bind.action == config::Action::Lock);
        if !state.locker_lost() || !wants_lock {
            return false;
        }
        start_locker(state);
        return true;
    }
    let Some(bind) = bind else {
        return false;
    };
    arm_repeat(state, &bind);
    tracing::debug!(action = ?bind.action, "keybind matched");
    match bind.action.clone() {
        config::Action::Close => state.close_focused(),
        config::Action::ToggleFloating => {
            let area = state.tiling_zone();
            state.toggle_floating(area);
        }
        config::Action::TogglePin => {
            let area = state.tiling_zone();
            state.toggle_pinned(area);
        }
        config::Action::ToggleMaximized => state.toggle_maximized(),
        config::Action::ToggleFullscreen => state.toggle_fullscreen(),
        config::Action::ToggleMinimized => state.toggle_minimized(),
        config::Action::Exit => state.should_exit = true,
        config::Action::FocusDirection(direction) => state.focus_direction(direction),
        config::Action::SwapDirection(direction) => state.swap_direction(direction),
        config::Action::Resize(dx, dy) => state.resize_focused(dx, dy),
        config::Action::ToggleSplit => state.toggle_split(),
        config::Action::TogglePseudo => state.toggle_pseudo(),
        config::Action::ToggleSpecial => state.toggle_special(),
        config::Action::MoveToSpecial => state.move_focused_to_special(),
        config::Action::WorkspaceNext => state.switch_workspace_relative(1),
        config::Action::WorkspacePrev => state.switch_workspace_relative(-1),
        config::Action::Lock => start_locker(state),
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
        config::Action::Overview => state.toggle_overview(),
        config::Action::SwitcherNext => state.switcher_step(1),
        config::Action::SwitcherPrev => state.switcher_step(-1),
        config::Action::SwapNext | config::Action::SwapPrev => {
            let delta = if bind.action == config::Action::SwapNext {
                1
            } else {
                -1
            };
            state.swap_focused(delta);
        }
        config::Action::LayoutNext => {
            state.cycle_layout();
        }
        config::Action::Spawn(cmd) => spawn_command(&cmd, &state.wayland_display, state.x_display),
    }
    true
}

/// Spawns `cmd` through `sh -c`, pointed at sora's Wayland socket so the
/// child joins this compositor instead of the parent session's.
pub fn spawn_command(cmd: &str, wayland_display: &str, x_display: Option<u32>) {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(cmd)
        .env("WAYLAND_DISPLAY", wayland_display)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(number) = x_display {
        command.env("DISPLAY", format!(":{number}"));
    }
    match command.spawn() {
        Ok(mut child) => {
            tracing::info!(cmd, "spawned");
            // Reap the child when it exits; otherwise every spawned command
            // stays behind as a zombie until sora itself quits.
            let reaper = std::thread::Builder::new()
                .name("sora-reaper".to_string())
                .spawn({
                    let cmd = cmd.to_string();
                    move || match child.wait() {
                        Ok(status) if !status.success() => {
                            tracing::warn!(cmd, %status, "spawned command failed");
                        }
                        _ => {}
                    }
                });
            if let Err(err) = reaper {
                tracing::warn!(error = %err, "failed to start child reaper");
            }
        }
        Err(err) => tracing::warn!(error = %err, cmd, "spawn failed"),
    }
}

/// Absolute pointer motion at a compositor-logical position.
pub fn pointer_motion(
    state: &mut Sora,
    pointer: &PointerHandle<Sora>,
    logical: Point<f64, smithay::utils::Logical>,
    time: u32,
) {
    state.mark_activity();
    // The last pixel starts one before the size: a pointer pushed against the
    // right or bottom edge must still be on the surface there.
    let limit = |span: i32| (span - 1).max(0) as f64;
    let logical = Point::from((
        logical.x.clamp(0.0, limit(state.output_size.w)),
        logical.y.clamp(0.0, limit(state.output_size.h)),
    ));
    tracing::debug!(?logical, "pointer motion");
    state.pointer_pos = logical;
    state.pointer_hidden = false;
    state.full_damage = true;
    if state.switcher.is_some() {
        state.switcher_hover(logical);
    } else if state.overview_takes(logical) {
        state.overview_hover(logical);
    } else if let Some(grab) = state.drag.clone() {
        state.apply_drag(&grab, logical);
    } else {
        // A held button belongs to the window it was pressed in.
        if !pointer.is_grabbed() {
            state.focus_hovered();
        }
        let focus = state.pointer_focus(logical);
        state.last_pointer_focus = focus.clone();
        let focus = focus
            .map(|(surface, origin)| (crate::state::PointerTargetFocus::Surface(surface), origin));
        let serial = state.next_serial();
        pointer.motion(
            state,
            focus,
            &MotionEvent {
                location: logical,
                serial,
                time,
            },
        );
        pointer.frame(state);
    }
}

/// Relative pointer motion (libinput mice/touchpads).
pub fn pointer_motion_relative(
    state: &mut Sora,
    pointer: &PointerHandle<Sora>,
    delta: Point<f64, smithay::utils::Logical>,
    accel: f64,
    time: u32,
) {
    let next = state.pointer_pos + delta.upscale(accel);
    pointer_motion(state, pointer, next, time);
}

/// Pointer button press/release.
pub fn pointer_button(
    state: &mut Sora,
    pointer: &PointerHandle<Sora>,
    button: Option<MouseButton>,
    button_code: u32,
    button_state: ButtonState,
    time: u32,
) {
    state.mark_activity();
    let serial = state.next_serial();
    let mut swallow = false;
    let drag_mods = effective_mods(state, &[state.config.input.mouse.drag_modifier]);
    let grab_active = !state.locked && state.popup_grab.as_ref().is_some_and(|g| !g.has_ended());
    let on_layer = if button_state == ButtonState::Pressed {
        state.layer_surface_at(state.pointer_pos).is_some()
    } else {
        false
    };
    if button_state == ButtonState::Pressed {
        if state.switcher.is_some() {
            state.switcher_click(state.pointer_pos);
            swallow = true;
        } else if state.overview_takes(state.pointer_pos) {
            match button {
                Some(MouseButton::Left) => state.overview_press(state.pointer_pos),
                Some(MouseButton::Middle) => state.overview_close_window(state.pointer_pos),
                _ => state.close_overview(),
            }
            swallow = true;
        } else if state.drag.is_some() {
            // The pointer belongs to the drag until its button is released.
            swallow = true;
        } else if matches!(button, Some(MouseButton::Left | MouseButton::Right))
            && !grab_active
            && !state.locked
            && state.held_mods & drag_mods != 0
            && !on_layer
            && let Some(index) = state.window_at(state.pointer_pos)
            && !state.windows[index].override_redirect
        {
            let id = state.windows[index].id;
            state.focus_window(index, serial);
            let resize = button == Some(MouseButton::Right);
            state.start_drag(id, resize, button_code, state.pointer_pos);
            swallow = state.drag.is_some();
        }
        if swallow && !state.swallowed_buttons.contains(&button_code) {
            state.swallowed_buttons.push(button_code);
        }
    } else {
        if state
            .drag
            .as_ref()
            .is_some_and(|grab| grab.button == button_code)
        {
            state.end_drag();
        }
        if button == Some(MouseButton::Left) {
            state.overview_release(state.pointer_pos);
        }
        // Clients get a release exactly when they got the press.
        let held = state.swallowed_buttons.len();
        state.swallowed_buttons.retain(|code| *code != button_code);
        swallow = state.swallowed_buttons.len() != held;
    }
    if !swallow {
        if !grab_active
            && !state.locked
            && button_state == ButtonState::Pressed
            && button == Some(MouseButton::Left)
        {
            if on_layer {
                state.focus_layer_at(state.pointer_pos, serial);
            } else if let Some(index) = state.window_at(state.pointer_pos)
                && !state.windows[index].override_redirect
            {
                state.focus_window(index, serial);
            }
        }
        tracing::debug!(
            button = button_code,
            ?button_state,
            pos = ?state.pointer_pos,
            "pointer button"
        );
        let button_event = ButtonEvent {
            serial,
            time,
            button: button_code,
            state: button_state,
        };
        pointer.button(state, &button_event);
        pointer.frame(state);
    }
}

/// Decoded scroll axis payload (shared by winit and libinput).
#[derive(Debug, Clone, Copy)]
pub struct AxisInput {
    pub source: AxisSource,
    pub amount_x: Option<f64>,
    pub amount_y: Option<f64>,
    pub v120_x: Option<f64>,
    pub v120_y: Option<f64>,
    pub time: u32,
}

/// Pointer scroll input; natural-scroll is applied per device kind.
pub fn pointer_axis(state: &mut Sora, pointer: &PointerHandle<Sora>, input: AxisInput) {
    state.mark_activity();
    if state.switcher.is_some() || state.overview_takes(state.pointer_pos) {
        return;
    }
    let AxisInput {
        source,
        amount_x,
        amount_y,
        v120_x,
        v120_y,
        time,
    } = input;
    let natural = match source {
        AxisSource::Finger => state.config.input.touchpad.natural_scroll,
        _ => state.config.input.mouse.natural_scroll,
    };
    let invert = |value: f64| if natural { -value } else { value };
    let vertical = invert(amount_y.or(v120_y).unwrap_or(0.0));
    if vertical != 0.0 && !state.locked {
        let code = if vertical > 0.0 {
            config::WHEEL_DOWN
        } else {
            config::WHEEL_UP
        };
        if find_bind(state, code).is_some() {
            let now = Instant::now();
            if state
                .last_wheel_bind
                .is_none_or(|last| now - last >= WHEEL_BIND_INTERVAL)
            {
                state.last_wheel_bind = Some(now);
                handle_keybind(state, code);
            }
            return;
        }
    }
    let mut frame = AxisFrame::new(time).source(source);
    if let Some(x) = amount_x {
        frame.axis.0 = invert(x);
    }
    if let Some(y) = amount_y {
        frame.axis.1 = invert(y);
    }
    if v120_x.is_some() || v120_y.is_some() {
        let sign = if natural { -1.0 } else { 1.0 };
        frame.v120 = Some((
            (v120_x.unwrap_or(0.0) * sign).round() as i32,
            (v120_y.unwrap_or(0.0) * sign).round() as i32,
        ));
    }
    if source == AxisSource::Wheel && frame.axis == (0.0, 0.0) {
        let step = 15.0;
        frame.axis = (
            frame.v120.map(|v| v.0 as f64).unwrap_or(0.0) / 120.0 * step,
            frame.v120.map(|v| v.1 as f64).unwrap_or(0.0) / 120.0 * step,
        );
    }
    // libinput reports lifted fingers as a scroll by 0. Clients need it as
    // `axis_stop`: without it browsers wait for the old gesture to go on.
    if source != AxisSource::Wheel {
        if amount_x == Some(0.0) {
            frame = frame.stop(Axis::Horizontal);
        }
        if amount_y == Some(0.0) {
            frame = frame.stop(Axis::Vertical);
        }
    }
    tracing::debug!(
        ?source,
        axis = ?frame.axis,
        v120 = ?frame.v120,
        "pointer axis"
    );
    pointer.axis(state, frame);
    pointer.frame(state);
}

/// Keyboard key press/release (keycode is xkb/evdev+8 as smithay delivers).
pub fn keyboard_input(
    state: &mut Sora,
    consumed_keys: &mut HashSet<u32>,
    keycode: Keycode,
    key_state: KeyState,
    time: u32,
) {
    state.mark_activity();
    let code: u32 = keycode.raw().saturating_sub(8);
    let pressed = key_state == KeyState::Pressed;
    let keyboard = state.keyboard.clone();
    let (consumed, mods_changed) =
        keyboard.input_intercept::<bool, _>(state, keycode, key_state, |state, mods, key| {
            // With `grp:alt_shift_toggle` the second key of Alt+Shift turns
            // into a layout switch and is no modifier for xkb any more; binds
            // still have to see it as held.
            let bit = group_key_modifier(code);
            if !pressed {
                state.group_mods &= !bit;
            } else if GROUP_KEYSYMS.contains(&key.modified_sym().raw()) {
                state.group_mods |= bit;
            }
            state.held_mods = mods_mask(mods) | state.group_mods;
            state.switcher_mods_changed();
            if pressed || state.key_repeat.is_some_and(|(held, _)| held == code) {
                state.key_repeat = None;
            }
            if pressed {
                // Works while locked too: it only leads to another login.
                let sym = key.modified_sym().raw();
                if SWITCH_VT.contains(&sym) {
                    state.pending_vt = Some((sym - SWITCH_VT.start()) as i32 + 1);
                    consumed_keys.insert(code);
                    return true;
                }
                if state.switcher.is_some() && !MODIFIER_KEYS.contains(&code) {
                    let step = find_bind(state, code).is_some_and(|bind| {
                        matches!(
                            bind.action,
                            config::Action::SwitcherNext | config::Action::SwitcherPrev
                        )
                    });
                    if step {
                        handle_keybind(state, code);
                    } else {
                        state.switcher_key(code);
                    }
                    consumed_keys.insert(code);
                    return true;
                }
                let over = (state.overview.as_ref()).is_some_and(|overview| overview.open());
                // A launcher above it gets what is typed.
                let typing = state.layer_has_keyboard();
                if over && !typing && !MODIFIER_KEYS.contains(&code) {
                    // Binds with a modifier, and keys like the volume, still work.
                    let plain = state.held_mods & !config::MOD_SHIFT == 0;
                    let own = plain && !find_bind(state, code).is_some_and(|b| b.locked);
                    if own || !handle_keybind(state, code) {
                        state.overview_key(code);
                    }
                    consumed_keys.insert(code);
                    return true;
                }
                if code == KEY_ESC && !state.locked && state.dismiss_popup_grab() {
                    consumed_keys.insert(code);
                    return true;
                }
                tracing::debug!(code, held_mods = state.held_mods, "key press");
                if !state.locked && state.shortcuts_inhibited() {
                    return false;
                }
                if handle_keybind(state, code) {
                    consumed_keys.insert(code);
                    return true;
                }
                false
            } else {
                consumed_keys.remove(&code)
            }
        });
    if consumed {
        return;
    }
    let serial = state.next_serial();
    keyboard.input_forward(state, keycode, key_state, serial, time, mods_changed);
}

/// Handles one winit backend event.
pub fn handle_winit_event(app: &mut App, event: WinitEvent) {
    match event {
        WinitEvent::Resized { .. } => {
            let output = app.state.output.clone();
            let scale = app
                .state
                .config
                .monitor_for(&output.name())
                .and_then(|monitor| monitor.scale)
                .unwrap_or_else(|| app.backend.scale_factor());
            app.state.set_xwayland_scale(scale);
            let refresh = crate::render::output_refresh_mhz(&app.state, app.backend.refresh_mhz());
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
            app.state.switcher_cancel();
            app.state.held_mods = 0;
            app.state.group_mods = 0;
            app.state.key_repeat = None;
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
            let scale = Scale::from(crate::render::output_scale(&app.state));
            let pos = Point::<f64, Physical>::from((event.x(), event.y()));
            let logical = pos.to_logical(scale);
            let time = event.time_msec();
            let App { state, pointer, .. } = app;
            pointer_motion(state, pointer, logical, time);
        }
        WinitEvent::Input(InputEvent::PointerAxis { event }) => {
            let App { state, pointer, .. } = app;
            let time = event.time_msec();
            pointer_axis(
                state,
                pointer,
                AxisInput {
                    source: event.source(),
                    amount_x: event.amount(Axis::Horizontal),
                    amount_y: event.amount(Axis::Vertical),
                    v120_x: event.amount_v120(Axis::Horizontal),
                    v120_y: event.amount_v120(Axis::Vertical),
                    time,
                },
            );
        }
        WinitEvent::Input(InputEvent::PointerButton { event }) => {
            let time = event.time_msec();
            let App { state, pointer, .. } = app;
            pointer_button(
                state,
                pointer,
                event.button(),
                event.button_code(),
                event.state(),
                time,
            );
        }
        WinitEvent::Input(InputEvent::TouchDown { event }) => {
            // The parent does not say beforehand whether it has a touch screen.
            if app.state.touch_screens == 0 {
                app.state.touch_screens_changed(true);
            }
            let scale = Scale::from(crate::render::output_scale(&app.state));
            let pos = Point::<f64, Physical>::from((event.x(), event.y())).to_logical(scale);
            app.state.touch_down(event.slot(), pos, event.time_msec());
            app.state.touch_frame();
        }
        WinitEvent::Input(InputEvent::TouchMotion { event }) => {
            let scale = Scale::from(crate::render::output_scale(&app.state));
            let pos = Point::<f64, Physical>::from((event.x(), event.y())).to_logical(scale);
            app.state.touch_motion(event.slot(), pos, event.time_msec());
            app.state.touch_frame();
        }
        WinitEvent::Input(InputEvent::TouchUp { event }) => {
            app.state.touch_up(event.slot(), event.time_msec());
            app.state.touch_frame();
        }
        WinitEvent::Input(InputEvent::TouchCancel { .. }) => app.state.touch_cancel(),
        WinitEvent::Input(InputEvent::Keyboard { event }) => {
            let keycode = event.key_code();
            let key_state = event.state();
            let time = event.time_msec();
            let App {
                state,
                consumed_keys,
                ..
            } = app;
            keyboard_input(state, consumed_keys, keycode, key_state, time);
        }
        _ => {}
    }
}

fn libinput_mouse_button(code: u32) -> Option<MouseButton> {
    match code {
        0x110 => Some(MouseButton::Left),
        0x111 => Some(MouseButton::Right),
        0x112 => Some(MouseButton::Middle),
        0x113 => Some(MouseButton::Back),
        0x114 => Some(MouseButton::Forward),
        _ => None,
    }
}

/// Applies configured touchpad/mouse settings to a libinput device: a new one,
/// or all of them after a change. Libinput defaults taps to disabled, so tap-to-click must be
/// enabled explicitly.
pub fn configure_libinput_device(state: &Sora, device: &mut smithay::reexports::input::Device) {
    use smithay::reexports::input::ScrollMethod;

    let touchpad = device.config_tap_finger_count() > 0;
    tracing::debug!(
        name = %device.name(),
        touchpad,
        pointer = device.has_capability(DeviceCapability::Pointer),
        keyboard = device.has_capability(DeviceCapability::Keyboard),
        touch = device.has_capability(DeviceCapability::Touch),
        "configuring input device"
    );
    if touchpad {
        let cfg = &state.config.input.touchpad;
        if let Err(err) = device.config_tap_set_enabled(cfg.tap_to_click) {
            tracing::warn!(?err, "tap-to-click config failed");
        }
        let _ = device.config_tap_set_drag_enabled(cfg.tap_to_click);
        // Natural scrolling is applied in `pointer_axis` for every backend;
        // enabling it in libinput as well would cancel it out.
        if device
            .config_scroll_methods()
            .contains(&ScrollMethod::TwoFinger)
        {
            let _ = device.config_scroll_set_method(ScrollMethod::TwoFinger);
        }
    }
}

/// Handles one libinput event from the native DRM backend.
pub fn handle_libinput_event(app: &mut App, event: InputEvent<LibinputInputBackend>) {
    match event {
        InputEvent::DeviceAdded { mut device } => {
            tracing::info!(name = %device.name(), "input device added");
            configure_libinput_device(&app.state, &mut device);
            if device.has_capability(DeviceCapability::Touch) {
                app.state.touch_screens_changed(true);
            }
            if let crate::app::RenderBackend::Drm(drm) = &mut app.backend {
                drm.devices.push(device);
            }
        }
        InputEvent::DeviceRemoved { device } => {
            tracing::info!(name = %device.name(), "input device removed");
            if let crate::app::RenderBackend::Drm(drm) = &mut app.backend {
                drm.devices.retain(|other| *other != device);
            }
            if device.has_capability(DeviceCapability::Touch) {
                app.state.touch_screens_changed(false);
            }
        }
        InputEvent::Keyboard { event } => {
            let keycode = event.key_code();
            let key_state = event.state();
            let time = event.time_msec();
            let App {
                state,
                consumed_keys,
                ..
            } = app;
            keyboard_input(state, consumed_keys, keycode, key_state, time);
        }
        InputEvent::PointerMotion { event } => {
            let delta = event.delta();
            let delta = Point::from((delta.x, delta.y));
            let time = event.time_msec();
            let touchpad = event.device().config_tap_finger_count() > 0;
            let accel = if touchpad {
                app.state.config.input.touchpad.accel
            } else {
                app.state.config.input.mouse.accel
            };
            let App { state, pointer, .. } = app;
            pointer_motion_relative(state, pointer, delta, accel, time);
        }
        InputEvent::PointerMotionAbsolute { event } => {
            let width = app.state.output_size.w.max(1) as f64;
            let height = app.state.output_size.h.max(1) as f64;
            let logical = Point::from((
                event.x_transformed(width as i32),
                event.y_transformed(height as i32),
            ));
            let time = event.time_msec();
            let App { state, pointer, .. } = app;
            pointer_motion(state, pointer, logical, time);
        }
        InputEvent::PointerButton { event } => {
            let time = event.time_msec();
            let App { state, pointer, .. } = app;
            pointer_button(
                state,
                pointer,
                libinput_mouse_button(event.button_code()),
                event.button_code(),
                event.state(),
                time,
            );
        }
        InputEvent::PointerAxis { event } => {
            let time = event.time_msec();
            let App { state, pointer, .. } = app;
            pointer_axis(
                state,
                pointer,
                AxisInput {
                    source: event.source(),
                    amount_x: event.amount(Axis::Horizontal),
                    amount_y: event.amount(Axis::Vertical),
                    v120_x: event.amount_v120(Axis::Horizontal),
                    v120_y: event.amount_v120(Axis::Vertical),
                    time,
                },
            );
        }
        InputEvent::GestureSwipeBegin { event } => {
            let event = pointer::GestureSwipeBeginEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                fingers: event.fingers(),
            };
            app.state.swipe_begin(&event);
        }
        InputEvent::GestureSwipeUpdate { event } => {
            app.state.swipe_update(&pointer::GestureSwipeUpdateEvent {
                time: event.time_msec(),
                delta: event.delta(),
            });
        }
        InputEvent::GestureSwipeEnd { event } => {
            let event = pointer::GestureSwipeEndEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                cancelled: event.cancelled(),
            };
            app.state.swipe_end(&event);
        }
        InputEvent::GesturePinchBegin { event } => {
            let event = pointer::GesturePinchBeginEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                fingers: event.fingers(),
            };
            app.state.pinch_begin(&event);
        }
        InputEvent::GesturePinchUpdate { event } => {
            app.state.pinch_update(&pointer::GesturePinchUpdateEvent {
                time: event.time_msec(),
                delta: event.delta(),
                scale: event.scale(),
                rotation: event.rotation(),
            });
        }
        InputEvent::GesturePinchEnd { event } => {
            let event = pointer::GesturePinchEndEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                cancelled: event.cancelled(),
            };
            app.state.pinch_end(&event);
        }
        InputEvent::GestureHoldBegin { event } => {
            let event = pointer::GestureHoldBeginEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                fingers: event.fingers(),
            };
            app.state.hold_begin(&event);
        }
        InputEvent::GestureHoldEnd { event } => {
            let event = pointer::GestureHoldEndEvent {
                serial: app.state.next_serial(),
                time: event.time_msec(),
                cancelled: event.cancelled(),
            };
            app.state.hold_end(&event);
        }
        InputEvent::TouchDown { event } => {
            let pos = app
                .state
                .touch_position(|size| event.position_transformed(size));
            app.state.touch_down(event.slot(), pos, event.time_msec());
        }
        InputEvent::TouchMotion { event } => {
            let pos = app
                .state
                .touch_position(|size| event.position_transformed(size));
            app.state.touch_motion(event.slot(), pos, event.time_msec());
        }
        InputEvent::TouchUp { event } => app.state.touch_up(event.slot(), event.time_msec()),
        InputEvent::TouchFrame { .. } => app.state.touch_frame(),
        InputEvent::TouchCancel { .. } => app.state.touch_cancel(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Action, test_support::TestServer};

    const ALT: u32 = 56;
    const SHIFT: u32 = 42;
    const KEY_Q: u32 = 16;

    fn key(server: &mut TestServer, consumed: &mut HashSet<u32>, code: u32, pressed: bool) {
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        keyboard_input(
            &mut server.state,
            consumed,
            Keycode::new(code + 8),
            state,
            0,
        );
    }

    fn bind(action: Action, repeat: bool, locked: bool) -> config::Bind {
        config::Bind {
            mods: vec![config::Modifier::Super, config::Modifier::Shift],
            key: KEY_Q,
            action,
            repeat,
            locked,
        }
    }

    #[test]
    fn a_focused_window_can_ask_for_all_keys() {
        use crate::test_support::Command;
        let mut server = TestServer::new();
        server.toplevel("a", "app");
        server.toplevel("vm", "app");
        server.call(Command::InhibitShortcuts);
        let quit = config::Bind {
            mods: vec![config::Modifier::Alt],
            ..bind(Action::Exit, false, false)
        };
        server.state.config.binds = vec![quit];
        let mut consumed = HashSet::new();
        let mut press = |server: &mut TestServer| {
            for (code, pressed) in [(ALT, true), (KEY_Q, true), (KEY_Q, false), (ALT, false)] {
                key(server, &mut consumed, code, pressed);
            }
            std::mem::take(&mut server.state.should_exit)
        };
        assert!(!press(&mut server));
        let serial = server.state.next_serial();
        server.state.focus_window(0, serial);
        assert!(press(&mut server), "only for the window that asked");
    }

    #[test]
    fn nested_alt_shift_binds_work_with_the_alt_shift_layout_toggle() {
        let mut server = TestServer::new();
        let keyboard = server.state.keyboard.clone();
        keyboard
            .set_xkb_config(
                &mut server.state,
                smithay::input::keyboard::XkbConfig {
                    layout: "us,ua",
                    options: Some("grp:alt_shift_toggle".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        server.state.nested = true;
        server.state.config.nested_modifier = Some(config::Modifier::Alt);
        server.state.config.binds = vec![bind(Action::Exit, false, false)];
        let mut consumed = HashSet::new();
        for order in [[ALT, SHIFT], [SHIFT, ALT]] {
            server.state.should_exit = false;
            for code in [order[0], order[1], KEY_Q] {
                key(&mut server, &mut consumed, code, true);
            }
            assert!(server.state.should_exit, "{order:?}");
            for code in [KEY_Q, order[1], order[0]] {
                key(&mut server, &mut consumed, code, false);
            }
            assert_eq!(server.state.held_mods, 0);
        }
    }

    #[test]
    fn pointer_pushed_into_a_corner_stays_on_the_bar_there() {
        let mut server = TestServer::new();
        server.layer_buffered(800, false);
        let pointer = server.state.seat.get_pointer().unwrap();
        for push in [5000.0, -5000.0] {
            let delta = Point::from((push, push));
            pointer_motion_relative(&mut server.state, &pointer, delta, 1.0, 1);
            let pos = server.state.pointer_pos;
            assert!(server.state.layer_surface_at(pos).is_some(), "{pos:?}");
        }
    }

    #[test]
    fn lifting_the_fingers_ends_the_scroll() {
        use crate::test_support::PointerEvent;
        use smithay::reexports::wayland_server::protocol::wl_pointer;
        let mut server = TestServer::new();
        server.toplevel_buffered("a", "app", 400, 400);
        server.state.windows[0].loc = Point::from((0, 0));
        let pointer = server.state.seat.get_pointer().unwrap();
        pointer_motion(&mut server.state, &pointer, Point::from((9.0, 9.0)), 1);
        let mut scroll = |amount| {
            server.pump_events();
            server.take_pointer_events();
            let input = AxisInput {
                source: AxisSource::Finger,
                amount_x: None,
                amount_y: Some(amount),
                v120_x: None,
                v120_y: None,
                time: 2,
            };
            pointer_axis(&mut server.state, &pointer, input);
            server.pump_events();
            let events = server.take_pointer_events();
            events
                .iter()
                .filter(|event| matches!(event, PointerEvent::AxisStop { axis } if *axis as u32 == wl_pointer::Axis::VerticalScroll as u32))
                .count()
        };
        assert_eq!(scroll(5.0), 0);
        assert_eq!(scroll(0.0), 1);
    }

    #[test]
    fn held_bind_repeats_until_released_and_only_opted_in_binds_work_locked() {
        let mut server = TestServer::new();
        let mut consumed = HashSet::new();
        server.state.held_mods = config::MOD_SUPER | config::MOD_SHIFT;
        server.state.config.binds = vec![bind(Action::Spawn("true".into()), true, true)];
        assert!(handle_keybind(&mut server.state, KEY_Q));
        assert!(server.state.key_repeat.is_some());
        key(&mut server, &mut consumed, KEY_Q, false);
        assert!(server.state.key_repeat.is_none());

        server.state.locked = true;
        server.state.held_mods = config::MOD_SUPER | config::MOD_SHIFT;
        assert!(handle_keybind(&mut server.state, KEY_Q));
        // `locked` never lets anything but `spawn` through.
        server.state.config.binds = vec![bind(Action::Exit, false, true)];
        assert!(!handle_keybind(&mut server.state, KEY_Q));
        assert!(!server.state.should_exit);
    }
}
