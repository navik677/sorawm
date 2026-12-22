//! Unix-socket control interface, hyprctl-style.
//!
//! One request per connection: a single text line, one line of response.
//! The socket lives in `$XDG_RUNTIME_DIR` (fallback `/tmp`).

use std::{
    io::{ErrorKind, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::state::Sora;

/// How long a connection may take to deliver its request line before it is
/// processed with whatever was received (or dropped if empty).
const REQUEST_TIMEOUT: Duration = Duration::from_millis(200);
const MAX_REQUEST_BYTES: usize = 1024;

/// A connection being read incrementally without blocking the main loop.
struct PendingConnection {
    stream: UnixStream,
    buf: Vec<u8>,
    deadline: Instant,
}

/// A long-lived `subscribe` connection receiving state-change events.
struct Subscriber {
    stream: UnixStream,
    last_workspace: String,
    last_active: String,
}

fn workspace_line(state: &Sora) -> String {
    format!(
        "workspace active={} count={}",
        state.active_workspace,
        state.layouts.len()
    )
}

fn active_window_text(state: &Sora) -> String {
    let Some(id) = state.focused_window() else {
        return "none".to_string();
    };
    match state.windows.iter().find(|entry| entry.id == id) {
        Some(entry) if !entry.title.is_empty() => {
            format!(
                "{} {}x{}",
                entry.title, entry.rect.size.w, entry.rect.size.h
            )
        }
        Some(entry) => format!(
            "{} {}x{}",
            entry.app_id, entry.rect.size.w, entry.rect.size.h
        ),
        None => format!("{id}"),
    }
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

/// Non-blocking server; `poll` is called from the main loop.
pub struct IpcServer {
    listener: UnixListener,
    pending: Vec<PendingConnection>,
    subscribers: Vec<Subscriber>,
}

impl IpcServer {
    pub fn bind() -> Option<Self> {
        let path = socket_path();
        // Replace a stale socket from a previous instance.
        if path.exists() {
            std::fs::remove_file(&path).ok()?;
        }
        let listener = UnixListener::bind(&path).ok()?;
        // Non-blocking: the main loop polls once per frame and must never
        // stall on an empty queue.
        listener.set_nonblocking(true).ok()?;
        tracing::info!(path = %path.display(), "ipc listening");
        Some(Self {
            listener,
            pending: Vec::new(),
            subscribers: Vec::new(),
        })
    }

    /// Accepts and answers any pending connection without ever blocking the
    /// main loop: reads are non-blocking and incomplete requests stay queued
    /// until their newline/EOF or the request timeout.
    pub fn poll(&mut self, state: &mut Sora) {
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if stream.set_nonblocking(true).is_err() {
                        continue;
                    }
                    self.pending.push(PendingConnection {
                        stream,
                        buf: Vec::new(),
                        deadline: Instant::now() + REQUEST_TIMEOUT,
                    });
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        let mut i = 0;
        while i < self.pending.len() {
            let mut ready = false;
            let mut buf = [0u8; 256];
            loop {
                match self.pending[i].stream.read(&mut buf) {
                    Ok(0) => {
                        ready = true;
                        break;
                    }
                    Ok(n) => {
                        self.pending[i].buf.extend_from_slice(&buf[..n]);
                        if self.pending[i].buf.contains(&b'\n')
                            || self.pending[i].buf.len() >= MAX_REQUEST_BYTES
                        {
                            ready = true;
                            break;
                        }
                    }
                    Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {
                        ready = true;
                        break;
                    }
                }
            }
            if !ready && Instant::now() >= self.pending[i].deadline {
                ready = true;
            }
            if !ready {
                i += 1;
                continue;
            }
            let mut connection = self.pending.remove(i);
            let request = String::from_utf8_lossy(&connection.buf);
            let request = request.trim();
            if request.is_empty() {
                continue;
            }
            if request == "subscribe" {
                tracing::debug!("ipc subscribe");
                let ws = workspace_line(state);
                let aw = active_window_line(state);
                let mut stream = connection.stream;
                let init = format!("{ws}\n{aw}\n");
                if stream.write_all(init.as_bytes()).is_ok() {
                    self.subscribers.push(Subscriber {
                        stream,
                        last_workspace: ws,
                        last_active: aw,
                    });
                }
                continue;
            }
            tracing::debug!(request, "ipc request");
            let response = process(state, request);
            let _ = connection.stream.write_all(response.as_bytes());
            let _ = connection.stream.write_all(b"\n");
            let _ = connection.stream.shutdown(std::net::Shutdown::Write);
        }

        if self.subscribers.is_empty() {
            return;
        }
        let ws = workspace_line(state);
        let aw = active_window_line(state);
        let mut dead: Vec<usize> = Vec::new();
        for (index, subscriber) in self.subscribers.iter_mut().enumerate() {
            let mut out = String::new();
            if subscriber.last_workspace != ws {
                out.push_str(&ws);
                out.push('\n');
                subscriber.last_workspace = ws.clone();
            }
            if subscriber.last_active != aw {
                out.push_str(&aw);
                out.push('\n');
                subscriber.last_active = aw.clone();
            }
            if !out.is_empty() && subscriber.stream.write_all(out.as_bytes()).is_err() {
                dead.push(index);
            }
        }
        for index in dead.into_iter().rev() {
            self.subscribers.remove(index);
        }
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
        "workspace" => match parts.next().and_then(|v| v.parse::<usize>().ok()) {
            Some(index) => {
                let serial = state.next_serial();
                state.switch_workspace(index, serial);
                "ok".to_string()
            }
            None => "error: workspace needs an index".to_string(),
        },
        "movetoworkspace" => match parts.next().and_then(|v| v.parse::<usize>().ok()) {
            Some(index) => {
                state.move_focused_to_workspace(index);
                "ok".to_string()
            }
            None => "error: movetoworkspace needs an index".to_string(),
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
        "togglefloating" => {
            let area = smithay::utils::Rectangle::from_size(state.output_size);
            state.toggle_floating(area);
            "ok".to_string()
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
