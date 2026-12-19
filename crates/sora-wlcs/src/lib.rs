//! WLCS integration module for sora (out-of-process).
//!
//! wlcs `dlopen`s this cdylib and drives the compositor through it:
//! `wlcs libsora_wlcs.so [gtest options]`.
//!
//! Unlike smithay's `wlcs_anvil` (which runs the compositor in-process),
//! sora is launched as a child process:
//!
//! - `start` spawns the compositor binary with a private `XDG_RUNTIME_DIR`
//!   and waits for its Wayland socket (the binary path comes from
//!   `SORA_BIN`, default `sora` on `PATH`),
//! - `create_client_socket` connects a fresh client to that socket,
//! - `stop` kills the child and cleans the private directory.
//!
//! Input injection and absolute window positioning are not implemented
//! (sora takes input from the parent session through winit and tiles
//! every window), so pointer/touch handles are no-ops and `position`
//! does nothing. Tests depending on those fail; `conformance/run.sh`
//! keeps an expected-failures allowlist for them.
//!
//! Note: sora's winit backend needs a parent session (it opens a nested
//! window), so this module works when wlcs runs inside a graphical
//! session, not on a bare VT.

use std::{
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use wayland_sys::{client::wl_display, client::wl_proxy, common::wl_fixed_t};
use wlcs::{
    Wlcs, extension_list,
    ffi_display_server_api::{
        WlcsExtensionDescriptor, WlcsIntegrationDescriptor, WlcsServerIntegration,
    },
    ffi_wrappers::wlcs_server,
    wlcs_server_integration,
};

wlcs_server_integration!(SoraDisplayServer);

/// Protocols sora actually advertises; wlcs skips groups whose extension
/// is missing from this list. Versions mirror `wayland-info` against sora.
static SUPPORTED_EXTENSIONS: &[WlcsExtensionDescriptor] = extension_list!(
    ("wl_compositor", 5),
    ("wl_subcompositor", 1),
    ("wl_shm", 2),
    ("wl_seat", 9),
    ("wl_output", 4),
    ("wl_data_device_manager", 3),
    ("xdg_wm_base", 6),
    ("zxdg_output_manager_v1", 3),
    ("zwlr_layer_shell_v1", 4),
    ("ext_foreign_toplevel_list_v1", 1),
);

static DESCRIPTOR: WlcsIntegrationDescriptor = WlcsIntegrationDescriptor {
    version: 1,
    num_extensions: SUPPORTED_EXTENSIONS.len(),
    supported_extensions: SUPPORTED_EXTENSIONS.as_ptr(),
};

/// How long `start` waits for the compositor socket to appear.
const SOCKET_TIMEOUT: Duration = Duration::from_secs(15);

struct SoraDisplayServer {
    child: Option<Child>,
    runtime_dir: Option<PathBuf>,
    socket: PathBuf,
}

impl Wlcs for SoraDisplayServer {
    type Pointer = NoopPointer;
    type Touch = NoopTouch;

    fn new() -> Self {
        Self {
            child: None,
            runtime_dir: None,
            socket: PathBuf::new(),
        }
    }

    fn start(&mut self) {
        // Private runtime dir: fresh state per test, and sora's socket
        // naming (sora-0, sora-1, ...) can't collide with a live session.
        let dir = std::env::temp_dir().join(format!("sora-wlcs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(&dir).is_err() {
            eprintln!("sora-wlcs: cannot create runtime dir {}", dir.display());
            return;
        }

        // sora's own socket lands in XDG_RUNTIME_DIR, but its winit backend
        // connects to the *parent* session through the same variable — so
        // symlink the parent socket into the private dir before overriding.
        let parent_wd = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        if let Ok(parent_rt) = std::env::var("XDG_RUNTIME_DIR") {
            let _ = std::os::unix::fs::symlink(
                std::path::Path::new(&parent_rt).join(&parent_wd),
                dir.join(&parent_wd),
            );
        }

        let bin = std::env::var("SORA_BIN").unwrap_or_else(|_| "sora".to_string());
        let log = std::env::var("SORA_WLCS_LOG").unwrap_or_else(|_| "warn".to_string());
        match Command::new(&bin)
            .env("XDG_RUNTIME_DIR", &dir)
            .env("RUST_LOG", log)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => self.child = Some(child),
            Err(err) => eprintln!("sora-wlcs: failed to spawn {bin}: {err}"),
        }

        // Wait for the Wayland socket to appear (or the child to die).
        self.socket = dir.join("sora-0");
        let deadline = Instant::now() + SOCKET_TIMEOUT;
        while Instant::now() < deadline {
            if self.socket.exists() {
                break;
            }
            let died = self
                .child
                .as_mut()
                .and_then(|child| child.try_wait().ok())
                .flatten()
                .is_some();
            if died {
                eprintln!(
                    "sora-wlcs: compositor exited before creating {}",
                    self.socket.display()
                );
                break;
            }
            sleep(Duration::from_millis(50));
        }
        self.runtime_dir = Some(dir);
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(dir) = self.runtime_dir.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn create_client_socket(&self) -> std::io::Result<OwnedFd> {
        // A fresh connected stream per client: wlcs owns and closes it.
        UnixStream::connect(&self.socket).map(Into::into)
    }

    fn position_window_absolute(
        &self,
        _display: *mut wl_display,
        _surface: *mut wl_proxy,
        _x: i32,
        _y: i32,
    ) {
        // sora tiles every window; absolute positioning does not apply.
    }

    fn create_pointer(&mut self) -> Option<Self::Pointer> {
        Some(NoopPointer)
    }

    fn create_touch(&mut self) -> Option<Self::Touch> {
        Some(NoopTouch)
    }

    fn get_descriptor(&self) -> &WlcsIntegrationDescriptor {
        &DESCRIPTOR
    }
}

/// Input handles that accept calls but inject nothing (see module docs).
struct NoopPointer;

impl wlcs::Pointer for NoopPointer {
    fn move_absolute(&mut self, _x: wl_fixed_t, _y: wl_fixed_t) {}
    fn move_relative(&mut self, _dx: wl_fixed_t, _dy: wl_fixed_t) {}
    fn button_up(&mut self, _button: i32) {}
    fn button_down(&mut self, _button: i32) {}
}

struct NoopTouch;

impl wlcs::Touch for NoopTouch {
    fn touch_down(&mut self, _x: wl_fixed_t, _y: wl_fixed_t) {}
    fn touch_move(&mut self, _x: wl_fixed_t, _y: wl_fixed_t) {}
    fn touch_up(&mut self) {}
}
