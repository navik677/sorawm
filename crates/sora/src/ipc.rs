//! Unix-socket control interface, hyprctl-style.
//!
//! One request per connection: a single text line, one line of response.
//! The socket lives in `$XDG_RUNTIME_DIR` (fallback `/tmp`).

use std::{
    io::{Read, Write},
    os::unix::net::UnixListener,
    path::PathBuf,
    time::Duration,
};

use crate::state::Sora;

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
        Some(Self { listener })
    }

    /// Accepts and answers any pending connection without blocking the loop
    /// for longer than the read timeout.
    pub fn poll(&self, state: &mut Sora) {
        for incoming in self.listener.incoming() {
            match incoming {
                Ok(stream) => handle_connection(stream, state),
                Err(_) => break,
            }
        }
    }
}

fn handle_connection(mut stream: std::os::unix::net::UnixStream, state: &mut Sora) {
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .ok();
    let mut buf = [0u8; 1024];
    let read = stream.read(&mut buf).unwrap_or(0);
    let request = String::from_utf8_lossy(&buf[..read]);
    let request = request.trim();
    if request.is_empty() {
        return;
    }
    tracing::debug!(request, "ipc request");
    let response = process(state, request);
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.write_all(b"\n");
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
        "activewindow" => {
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
        "workspaces" => format!(
            "active={} count={}",
            state.active_workspace,
            state.layouts.len()
        ),
        "version" => format!("sora {}", env!("CARGO_PKG_VERSION")),
        other => format!("error: unknown command {other}"),
    }
}
