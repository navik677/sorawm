//! Unix-socket control interface, hyprctl-style.
//!
//! One request per connection: a single text line, one line of response.
//! A long-lived `subscribe` connection receives state-change events.
//! The socket lives in `$XDG_RUNTIME_DIR` (fallback `/tmp`).

use std::{
    cell::{Cell, RefCell},
    io::{self, ErrorKind, Read, Write},
    os::fd::{AsFd, BorrowedFd},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    rc::Rc,
};

use calloop::{LoopHandle, PostAction, generic::Generic};

use crate::{
    App, layout::LayoutMode, night::Mode, state::Sora, zwlr_toplevel::ZwlrToplevelHandler as _,
};

/// Maximum bytes accepted for a single request line.
const MAX_REQUEST_BYTES: usize = 1024;

/// A unix stream shared between a calloop source and the subscriber list.
#[derive(Clone)]
struct SharedStream(Rc<UnixStream>);

impl AsFd for SharedStream {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

fn write_stream(stream: &SharedStream, bytes: &[u8]) -> io::Result<()> {
    let mut writer: &UnixStream = &stream.0;
    writer.write_all(bytes)
}

/// A long-lived `subscribe` connection receiving state-change events.
struct Subscriber {
    stream: SharedStream,
    last: [String; EVENTS],
}

const EVENTS: usize = 9;

/// One line for each thing that subscribers are told about.
fn event_lines(state: &Sora) -> [String; EVENTS] {
    [
        workspace_line(state),
        tags_line(state),
        active_window_line(state),
        state.keyboard_line.clone(),
        theme_line(state),
        awake_line(state),
        state.night_line(),
        game_line(state),
        format!("outputs {}", outputs_line(state)),
    ]
}

/// `[appearance] theme_mode` and what it means now.
fn theme_line(state: &Sora) -> String {
    let mode = state.config.theme_mode;
    format!(
        "theme mode={} scheme={}",
        mode.map_or("none", |mode| mode.name()),
        mode.map_or("dark", |mode| mode.now().name())
    )
}

/// Whether `awake on` holds back `[idle]`.
fn awake_line(state: &Sora) -> String {
    format!("awake {}", if state.idle.awake { "on" } else { "off" })
}

fn game_line(state: &Sora) -> String {
    format!("gamemode {}", if state.game_mode { "on" } else { "off" })
}

/// `on`, `off` or `toggle`, seen from what it is now.
fn switch(word: &str, now: bool) -> Option<bool> {
    match word {
        "on" => Some(true),
        "off" => Some(false),
        "toggle" => Some(!now),
        _ => None,
    }
}

fn workspace_line(state: &Sora) -> String {
    format!(
        "workspace active={} count={}",
        state.active_workspace,
        state.layouts.len()
    )
}

fn tags_line(state: &Sora) -> String {
    let occupied = state
        .occupied_tags()
        .iter()
        .map(|tag| tag.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "tags active={} occupied={} layout={} count={}",
        state.active_workspace,
        occupied,
        state.active_layout().name(),
        state.layouts.len()
    )
}

/// All screens as one line of JSON, from left to right.
fn outputs_line(state: &Sora) -> String {
    let current = (&state.output, state.active_workspace);
    let others = (state.screens.iter()).map(|screen| (&screen.output, screen.active_workspace));
    let mut screens: Vec<_> = std::iter::once(current).chain(others).collect();
    screens.sort_by_key(|(output, _)| (output.current_location().x, output.current_location().y));
    let screens = (screens.into_iter())
        .map(|(output, workspace)| {
            let place = output.current_location();
            let size = crate::screens::logical_size(output);
            format!(
                "{{\"name\":{},\"workspace\":{workspace},\"focused\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{},\"scale\":{}}}",
                json(&output.name()),
                *output == state.output,
                place.x,
                place.y,
                size.w,
                size.h,
                output.current_scale().fractional_scale(),
            )
        })
        .collect::<Vec<_>>();
    format!("[{}]", screens.join(","))
}

fn active_window_text(state: &Sora) -> String {
    let Some(id) = state.focused_window() else {
        return "none".to_string();
    };
    match state.windows.iter().find(|entry| entry.id == id) {
        Some(entry) => {
            let name = if entry.title.is_empty() {
                &entry.app_id
            } else {
                &entry.title
            };
            // Clients choose their titles; a newline would forge extra lines
            // in this line-oriented protocol.
            let name = name.replace(char::is_control, " ");
            format!("{name} {}x{}", entry.rect.size.w, entry.rect.size.h)
        }
        None => format!("{id}"),
    }
}

/// `text` as a JSON string.
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// All windows as one line of JSON, from the lowest to the topmost.
fn windows_line(state: &Sora) -> String {
    let windows = (state.windows.iter())
        .filter(|entry| !entry.utility && !entry.override_redirect)
        .map(|entry| {
            let rect = entry.rect;
            format!(
                "{{\"id\":{},\"title\":{},\"app\":{},\"workspace\":{},\"visible\":{},\"focused\":{},\"floating\":{},\"pinned\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
                entry.id,
                json(&entry.title),
                json(&entry.app_id),
                entry.workspace,
                state.workspace_visible(entry.workspace) && !entry.minimized,
                state.focused == Some(entry.id),
                entry.floating,
                entry.stays(),
                rect.loc.x,
                rect.loc.y,
                rect.size.w,
                rect.size.h
            )
        })
        .collect::<Vec<_>>();
    format!("[{}]", windows.join(","))
}

fn active_window_line(state: &Sora) -> String {
    format!("activewindow {}", active_window_text(state))
}

/// Path of the control socket for this user.
pub fn socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("sora.sock")
}

/// Server state kept by the compositor; the listener and per-connection
/// event sources are owned by the calloop loop.
pub struct IpcServer {
    subscribers: RefCell<Vec<Subscriber>>,
}

/// One accepted IPC connection handled by calloop as its own source.
struct IpcConn {
    stream: SharedStream,
    buf: RefCell<Vec<u8>>,
    subscribed: Cell<bool>,
}

impl AsFd for IpcConn {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

/// Binds the IPC listener and registers it (and every accepted connection)
/// in the calloop event loop.
pub fn install(handle: &LoopHandle<'static, App>) -> Option<IpcServer> {
    let path = socket_path();
    // Replace a stale socket from a previous instance.
    if path.exists() {
        std::fs::remove_file(&path).ok()?;
    }
    let listener = UnixListener::bind(&path).ok()?;
    listener.set_nonblocking(true).ok()?;
    tracing::info!(path = %path.display(), "ipc listening");

    let accept_handle = handle.clone();
    handle
        .insert_source(
            Generic::new(listener, calloop::Interest::READ, calloop::Mode::Level),
            move |_, listener, _app: &mut App| {
                loop {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if stream.set_nonblocking(true).is_err() {
                                continue;
                            }
                            let conn = IpcConn {
                                stream: SharedStream(Rc::new(stream)),
                                buf: RefCell::new(Vec::new()),
                                subscribed: Cell::new(false),
                            };
                            let inserted = accept_handle.insert_source(
                                Generic::new(conn, calloop::Interest::READ, calloop::Mode::Level),
                                |_, conn, app: &mut App| Ok(conn.on_readable(app)),
                            );
                            if let Err(err) = inserted {
                                tracing::warn!(error = %err, "failed to register ipc connection");
                            }
                        }
                        Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                        Err(_) => break,
                    }
                }
                Ok(PostAction::Continue)
            },
        )
        .ok()?;
    Some(IpcServer {
        subscribers: RefCell::new(Vec::new()),
    })
}

impl IpcConn {
    /// Reads whatever is available without blocking and handles a complete
    /// request line. Returns a calloop action: pending/subscribed connections
    /// stay registered, answered one-shot connections are removed.
    fn on_readable(&self, app: &mut App) -> PostAction {
        let mut tmp = [0u8; 256];
        if self.subscribed.get() {
            // Subscribers only write; readable means EOF or unexpected input.
            let mut reader: &UnixStream = &self.stream.0;
            match reader.read(&mut tmp) {
                Ok(0) => {
                    if let Some(ipc) = &app.ipc {
                        ipc.remove_subscriber(&self.stream);
                    }
                    let _ = self.stream.0.shutdown(std::net::Shutdown::Both);
                    return PostAction::Remove;
                }
                Ok(_) => return PostAction::Continue,
                Err(err) if err.kind() == ErrorKind::WouldBlock => return PostAction::Continue,
                Err(_) => {
                    if let Some(ipc) = &app.ipc {
                        ipc.remove_subscriber(&self.stream);
                    }
                    return PostAction::Remove;
                }
            }
        }
        loop {
            let mut reader: &UnixStream = &self.stream.0;
            match reader.read(&mut tmp) {
                Ok(0) => {
                    if self.buf.borrow().is_empty() {
                        return PostAction::Remove;
                    }
                    break;
                }
                Ok(n) => {
                    let mut buf = self.buf.borrow_mut();
                    buf.extend_from_slice(&tmp[..n]);
                    if buf.contains(&b'\n') || buf.len() >= MAX_REQUEST_BYTES {
                        break;
                    }
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => return PostAction::Continue,
                Err(_) => return PostAction::Remove,
            }
        }

        let request = {
            let buf = self.buf.borrow();
            String::from_utf8_lossy(&buf).trim().to_string()
        };
        self.buf.borrow_mut().clear();
        if request.is_empty() {
            return PostAction::Continue;
        }
        if request == "subscribe" {
            tracing::debug!("ipc subscribe");
            app.state.update_keyboard_line();
            let lines = event_lines(&app.state);
            let init = lines.join("\n") + "\n";
            if write_stream(&self.stream, init.as_bytes()).is_err() {
                return PostAction::Remove;
            }
            if let Some(ipc) = &app.ipc {
                ipc.add_subscriber(self.stream.clone(), lines);
            }
            self.subscribed.set(true);
            return PostAction::Continue;
        }
        tracing::debug!(%request, "ipc request");
        let response = if request == "reload" {
            match app.reload_config() {
                Ok(()) => "ok".to_string(),
                Err(err) => format!("error: {}", err.replace(char::is_control, " ")),
            }
        } else if let Some(word) = request.strip_prefix("gamemode") {
            match (word.trim(), switch(word.trim(), app.state.game_mode)) {
                ("", _) => game_line(&app.state),
                (_, Some(on)) => match app.set_game_mode(on) {
                    Ok(()) => game_line(&app.state),
                    Err(err) => format!("error: {}", err.replace(char::is_control, " ")),
                },
                _ => "error: gamemode needs on|off|toggle".to_string(),
            }
        } else if let Some(name) = request.strip_prefix("output")
            && (name.is_empty() || name.starts_with(' '))
        {
            app.output_line(name.trim())
        } else {
            process(&mut app.state, &request)
        };
        let _ = write_stream(&self.stream, format!("{response}\n").as_bytes());
        let _ = self.stream.0.shutdown(std::net::Shutdown::Write);
        PostAction::Remove
    }
}

impl IpcServer {
    fn add_subscriber(&self, stream: SharedStream, last: [String; EVENTS]) {
        self.subscribers
            .borrow_mut()
            .push(Subscriber { stream, last });
    }

    fn remove_subscriber(&self, stream: &SharedStream) {
        self.subscribers
            .borrow_mut()
            .retain(|sub| !Rc::ptr_eq(&sub.stream.0, &stream.0));
    }

    /// Pushes changed lines to all subscribers.
    pub fn broadcast(&self, state: &Sora) {
        let mut subscribers = self.subscribers.borrow_mut();
        if subscribers.is_empty() {
            return;
        }
        let lines = event_lines(state);
        subscribers.retain_mut(|subscriber| {
            let mut out = String::new();
            for (last, line) in subscriber.last.iter_mut().zip(&lines) {
                if last != line {
                    out.push_str(line);
                    out.push('\n');
                    last.clone_from(line);
                }
            }
            if out.is_empty() || write_stream(&subscriber.stream, out.as_bytes()).is_ok() {
                return true;
            }
            // Too slow or gone. Closing the socket tells the client it lost
            // events and wakes the calloop source so it is removed as well.
            let _ = subscriber.stream.0.shutdown(std::net::Shutdown::Both);
            false
        });
    }
}

/// Executes one control command and renders its response line.
fn process(state: &mut Sora, request: &str) -> String {
    let mut parts = request.split_whitespace();
    match parts.next().unwrap_or("") {
        "close" => {
            state.close_focused();
            "ok".to_string()
        }
        "workspace" | "tag" => match parts.next().and_then(|v| v.parse::<usize>().ok()) {
            Some(index) => {
                let serial = state.next_serial();
                state.switch_workspace(index, serial);
                "ok".to_string()
            }
            None => "error: workspace needs an index".to_string(),
        },
        "movetoworkspace" | "movetotag" => {
            match parts.next().and_then(|v| v.parse::<usize>().ok()) {
                Some(index) => {
                    state.move_focused_to_workspace(index);
                    "ok".to_string()
                }
                None => "error: movetoworkspace needs an index".to_string(),
            }
        }
        "layout" => match parts.next() {
            None => format!("layout {}", state.active_layout().name()),
            Some("next") => {
                let mode = state.cycle_layout();
                format!("layout {}", mode.name())
            }
            Some(name) => match LayoutMode::parse(name) {
                Some(mode) => {
                    state.set_layout_mode(mode);
                    format!("layout {}", mode.name())
                }
                None => "error: layout needs spiral|master|grid|next".to_string(),
            },
        },
        "tags" => tags_line(state),
        "theme" => theme_line(state),
        "keyboard" => match parts.next() {
            None => {
                state.update_keyboard_line();
                state.keyboard_line.clone()
            }
            Some("next") => {
                state.next_keyboard_layout();
                state.keyboard_line.clone()
            }
            Some(_) => "error: keyboard takes no argument or next".to_string(),
        },
        "focus" => match parts.next() {
            Some("next") | Some("r") | Some("l") => {
                let serial = state.next_serial();
                state.cycle_focus(1, serial);
                "ok".to_string()
            }
            Some("prev") | Some("p") => {
                let serial = state.next_serial();
                state.cycle_focus(-1, serial);
                "ok".to_string()
            }
            _ => "error: focus needs next|prev".to_string(),
        },
        "windows" => windows_line(state),
        "outputs" => outputs_line(state),
        word @ ("focusoutput" | "movetooutput") => {
            let wanted = parts.next().unwrap_or("next");
            let done = match word {
                "focusoutput" => state.go_to_screen(wanted),
                _ => state.move_to_screen(wanted),
            };
            match done {
                true => "ok".to_string(),
                false => "error: no such other screen".to_string(),
            }
        }
        "zoom" => {
            match parts.next() {
                None => {}
                Some("in") => state.zoom_step(true),
                Some("out") => state.zoom_step(false),
                Some("off") => state.set_zoom(1.0),
                Some(level) => match level.parse() {
                    Ok(level) => state.set_zoom(level),
                    Err(_) => return "error: zoom needs in|out|off or a number".to_string(),
                },
            }
            let target = state.zoom.as_ref().map_or(1.0, |zoom| zoom.target);
            format!("zoom {target:.2}")
        }
        "overview" => {
            let open = (state.overview.as_ref()).is_some_and(|overview| overview.open());
            match (parts.next(), open) {
                (None | Some("toggle"), _) => state.toggle_overview(),
                (Some("on"), _) => state.set_overview(true),
                (Some("off"), _) => state.set_overview(false),
                _ => return "error: overview needs on|off|toggle".to_string(),
            }
            "ok".to_string()
        }
        "focuswindow" => match parts.next().and_then(|id| id.parse().ok()) {
            Some(id) if state.windows.iter().any(|entry| entry.id == id) => {
                state.zwlr_activate_window(id);
                "ok".to_string()
            }
            _ => "error: focuswindow needs the id of a window".to_string(),
        },
        "togglefloating" => {
            let area = state.tiling_zone();
            state.toggle_floating(area);
            "ok".to_string()
        }
        "togglepin" => {
            let area = state.tiling_zone();
            state.toggle_pinned(area);
            "ok".to_string()
        }
        "lock" => match state.start_locker() {
            Ok(()) => "ok".to_string(),
            Err(reason) => format!("error: {reason}"),
        },
        "lockstatus" => if !state.locked {
            "unlocked"
        } else if state.locker_lost() {
            "locked no-locker"
        } else {
            "locked"
        }
        .to_string(),
        "awake" => match parts.next() {
            None => awake_line(state),
            Some(word) => match switch(word, state.idle.awake) {
                Some(on) => {
                    state.set_awake(on);
                    awake_line(state)
                }
                None => "error: awake needs on|off|toggle".to_string(),
            },
        },
        "nightlight" => {
            if let Some(word) = parts.next() {
                let mode = match (word, state.night.on) {
                    ("toggle", true) => Some(Mode::Off),
                    ("toggle", false) => Some(Mode::On),
                    _ => Mode::parse(word),
                };
                if mode.is_none() {
                    return "error: nightlight needs on|off|auto|toggle".to_string();
                }
                state.night.chosen = mode;
                state.tick_night();
            }
            state.night_line()
        }
        "screen" => {
            if let Some(word) = parts.next() {
                match switch(word, !state.screen_off()) {
                    Some(on) => state.set_screen_off(!on),
                    None => return "error: screen needs on|off|toggle".to_string(),
                }
            }
            format!("screen {}", if state.screen_off() { "off" } else { "on" })
        }
        "exit" => {
            state.should_exit = true;
            "ok".to_string()
        }
        "activewindow" => active_window_text(state),
        "workspaces" => format!(
            "active={} count={}",
            state.active_workspace,
            state.layouts.len()
        ),
        "version" => format!("sora {}", env!("CARGO_PKG_VERSION")),
        other => format!("error: unknown command {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_listed_as_json_and_can_be_focused() {
        let mut server = TestServer::new();
        server.toplevel("say \"hi\"\n\\", "app");
        server.toplevel("b", "app");
        let state = &mut server.state;
        let line = process(state, "windows");
        assert!(
            line.contains(r#""title":"say \"hi\" \\","app":"app""#),
            "{line}"
        );
        assert!(!line.contains('\n'));
        let first = state.windows[0].id;
        assert_eq!(process(state, &format!("focuswindow {first}")), "ok");
        assert_eq!(state.focused, Some(first));
        assert!(process(state, "focuswindow 999").starts_with("error"));
    }

    #[test]
    fn awake_and_screen_answer_with_what_is_now() {
        let mut server = TestServer::new();
        let state = &mut server.state;
        assert_eq!(process(state, "awake"), "awake off");
        assert_eq!(process(state, "awake toggle"), "awake on");
        assert!(event_lines(state).contains(&"awake on".to_string()));
        assert_eq!(process(state, "screen off"), "screen off");
        assert_eq!(process(state, "screen off"), "screen off");
        assert_eq!(process(state, "screen toggle"), "screen on");
        assert!(process(state, "awake maybe").starts_with("error"));
    }

    use crate::test_support::TestServer;
    use std::time::Duration;

    trait ReadExt {
        fn read_available(&mut self) -> String;
    }

    impl ReadExt for UnixStream {
        fn read_available(&mut self) -> String {
            let mut out = Vec::new();
            let mut buf = [0u8; 512];
            loop {
                match self.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => out.extend_from_slice(&buf[..n]),
                    Err(_) => break,
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        }
    }

    #[test]
    fn process_handles_commands() {
        let mut server = TestServer::new();
        server.toplevel("term-a", "foot");
        let zone = smithay::utils::Rectangle::from_size(smithay::utils::Size::from((1000, 800)));
        server.state.apply_layout(zone);
        let state = &mut server.state;
        assert_eq!(process(state, "workspaces"), "active=0 count=3");
        assert_eq!(
            process(state, "version"),
            format!("sora {}", env!("CARGO_PKG_VERSION"))
        );
        assert!(process(state, "bogus").starts_with("error"));
        assert!(process(state, "workspace nope").starts_with("error"));
        assert_eq!(process(state, "activewindow"), "term-a 1000x800");
        assert_eq!(process(state, "workspace 1"), "ok");
        assert_eq!(state.active_workspace, 1);
        assert_eq!(process(state, "activewindow"), "none");
        assert_eq!(process(state, "workspace 0"), "ok");
        assert_eq!(process(state, "movetoworkspace 2"), "ok");
        assert_eq!(process(state, "layout"), "layout spiral");
        assert_eq!(process(state, "layout master"), "layout master");
        assert_eq!(state.active_layout(), LayoutMode::Master);
        assert_eq!(process(state, "layout next"), "layout grid");
        assert_eq!(
            process(state, "layout nope"),
            "error: layout needs spiral|master|grid|next"
        );
        assert_eq!(process(state, "tag 1"), "ok");
        assert_eq!(state.active_workspace, 1);
        assert_eq!(process(state, "tag 0"), "ok");
        assert_eq!(process(state, "exit"), "ok");
        assert!(state.should_exit);
    }

    #[test]
    fn tags_and_layout_commands() {
        let mut server = TestServer::new();
        server.toplevel("a", "foot");
        server.toplevel("b", "foot");
        let zone = smithay::utils::Rectangle::from_size(smithay::utils::Size::from((1000, 800)));
        server.state.apply_layout(zone);
        let state = &mut server.state;
        assert_eq!(
            process(state, "tags"),
            "tags active=0 occupied=0 layout=spiral count=3"
        );
        assert_eq!(process(state, "movetoworkspace 2"), "ok");
        assert_eq!(
            process(state, "tags"),
            "tags active=0 occupied=0,2 layout=spiral count=3"
        );
        assert_eq!(process(state, "tag 2"), "ok");
        assert_eq!(state.active_workspace, 2);
        assert_eq!(process(state, "movetotag 1"), "ok");
        assert_eq!(
            process(state, "tags"),
            "tags active=2 occupied=0,1 layout=spiral count=3"
        );
        assert_eq!(process(state, "tag 1"), "ok");
        assert_eq!(state.active_workspace, 1);
        assert_eq!(process(state, "layout grid"), "layout grid");
        assert_eq!(
            process(state, "tags"),
            "tags active=1 occupied=0,1 layout=grid count=3"
        );
    }

    #[test]
    fn subscribe_lines_and_broadcast() {
        let mut server = TestServer::new();
        server.toplevel("term", "foot");
        let zone = smithay::utils::Rectangle::from_size(smithay::utils::Size::from((1000, 800)));
        server.state.apply_layout(zone);
        let state = &mut server.state;
        assert_eq!(workspace_line(state), "workspace active=0 count=3");
        assert_eq!(active_window_line(state), "activewindow term 1000x800");

        let (server_end, mut client_end) = UnixStream::pair().unwrap();
        client_end
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let ipc = IpcServer {
            subscribers: RefCell::new(vec![Subscriber {
                stream: SharedStream(Rc::new(server_end)),
                last: event_lines(state),
            }]),
        };
        // No change -> no event written.
        ipc.broadcast(state);
        assert_eq!(client_end.read_available(), "");
        // Switching workspace changes both lines.
        let serial = state.next_serial();
        state.switch_workspace(1, serial);
        ipc.broadcast(state);
        let text = client_end.read_available();
        assert!(text.contains("workspace active=1 count=3"), "{text}");
        assert!(text.contains("tags active=1 occupied="), "{text}");
        assert!(text.contains("activewindow none"), "{text}");
    }

    #[test]
    fn keyboard_layout_is_reported_and_switched() {
        let mut server = TestServer::new();
        let state = &mut server.state;
        state.config.input.keyboard.layout = "us,ua".to_string();
        let keyboard = state.keyboard.clone();
        let config = smithay::input::keyboard::XkbConfig {
            layout: "us,ua",
            ..Default::default()
        };
        keyboard.set_xkb_config(state, config).unwrap();
        assert_eq!(
            process(state, "keyboard"),
            "keyboard layout=us index=0 caps=off name=English (US)"
        );
        assert_eq!(
            process(state, "keyboard next"),
            "keyboard layout=ua index=1 caps=off name=Ukrainian"
        );
        assert!(process(state, "keyboard next").contains("layout=us"));
        assert!(process(state, "keyboard bogus").starts_with("error"));
    }

    #[test]
    fn window_titles_cannot_forge_protocol_lines() {
        let mut server = TestServer::new();
        server.toplevel("x\nworkspace active=9", "foot");
        let line = active_window_line(&server.state);
        assert!(!line.contains('\n'), "{line:?}");
    }
}
