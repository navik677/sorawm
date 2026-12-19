//! Minimal solid-color test client for debugging compositor rendering.
//!
//! Maps a single 200x150 xdg-toplevel with a solid magenta shm buffer and
//! commits it once. Used to isolate compositor texture-path bugs.

use std::os::unix::io::AsFd;

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{
        wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_subcompositor,
        wl_subsurface, wl_surface,
    },
};
use wayland_protocols::{
    ext::foreign_toplevel_list::v1::client::{
        ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
        ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
    },
    ext::session_lock::v1::client::{
        ext_session_lock_manager_v1::{self, ExtSessionLockManagerV1},
        ext_session_lock_surface_v1::{self, ExtSessionLockSurfaceV1},
        ext_session_lock_v1::{self, ExtSessionLockV1},
    },
    wp::idle_inhibit::zv1::client::{
        zwp_idle_inhibit_manager_v1::{self, ZwpIdleInhibitManagerV1},
        zwp_idle_inhibitor_v1::{self, ZwpIdleInhibitorV1},
    },
    xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
};

use wayland_client::protocol::wl_output;

const WIDTH: i32 = 200;
const HEIGHT: i32 = 150;

#[derive(Default)]
struct Client {
    compositor: Option<wl_compositor::WlCompositor>,
    subcompositor: Option<wl_subcompositor::WlSubcompositor>,
    subsurface: Option<wl_subsurface::WlSubsurface>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    surface: Option<wl_surface::WlSurface>,
    buffer: Option<wl_buffer::WlBuffer>,
    child: Option<wl_surface::WlSurface>,
    child_buffer: Option<wl_buffer::WlBuffer>,
    committed: bool,
}

impl Client {
    fn make_buffer(&mut self, qh: &QueueHandle<Self>) -> Option<wl_buffer::WlBuffer> {
        let size = (WIDTH * HEIGHT * 4) as usize;
        // A tmpfs file: wayland shm pools need a real fd to dup.
        let path = format!("/dev/shm/sora-test-client-{}.bin", std::process::id());
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .ok()?;
        file.set_len(size as u64).ok()?;
        let mut mmap = unsafe { memmap2::MmapMut::map_mut(&file) }.ok()?;
        // Solid magenta, ARGB8888.
        for px in mmap.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0xff, 0xff, 0x00, 0xff]);
        }
        let shm = self.shm.as_ref()?;
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            WIDTH,
            HEIGHT,
            WIDTH * 4,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        drop(mmap);
        let _ = std::fs::remove_file(&path);
        Some(buffer)
    }

    fn commit_once(&mut self) {
        if self.committed {
            return;
        }
        let (Some(surface), Some(buffer)) = (self.surface.as_ref(), self.buffer.as_ref()) else {
            return;
        };
        if let (Some(child), Some(cbuf)) = (self.child.as_ref(), self.child_buffer.as_ref()) {
            child.attach(Some(cbuf), 0, 0);
            child.commit();
        }
        surface.attach(Some(buffer), 0, 0);
        surface.commit();
        self.committed = true;
        eprintln!("test-client: committed {WIDTH}x{HEIGHT} magenta buffer");
    }

    fn make_child_buffer(&mut self, qh: &QueueHandle<Self>) -> Option<wl_buffer::WlBuffer> {
        let (w, h) = (80, 40);
        let size = (w * h * 4) as usize;
        let path = "/dev/shm/sora-test-client-child.bin".to_string();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .ok()?;
        file.set_len(size as u64).ok()?;
        let mut mmap = unsafe { memmap2::MmapMut::map_mut(&file) }.ok()?;
        // Solid yellow child.
        for px in mmap.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0xff, 0xff, 0xff, 0x00]);
        }
        let shm = self.shm.as_ref()?;
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
        pool.destroy();
        drop(mmap);
        let _ = std::fs::remove_file(&path);
        Some(buffer)
    }

    // Probe #5: resize to a new buffer size (like foot after configure).
    fn commit_resize(&mut self, qh: &QueueHandle<Self>, w: i32, h: i32) {
        let Some(surface) = self.surface.as_ref() else {
            return;
        };
        let Some(shm) = self.shm.as_ref() else { return };
        let size = (w * h * 4) as usize;
        let path = "/dev/shm/sora-test-client-resize.bin".to_string();
        let Ok(file) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
        else {
            return;
        };
        if file.set_len(size as u64).is_err() {
            return;
        }
        let Ok(mut mmap) = (unsafe { memmap2::MmapMut::map_mut(&file) }) else {
            return;
        };
        for px in mmap.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0x00, 0xff, 0x00, 0xff]); // opaque green
        }
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
        pool.destroy();
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        eprintln!("test-client: resize commit {w}x{h} green");
        drop(mmap);
        let _ = std::fs::remove_file(&path);
    }

    // Probe #14: foot-like commit: same-size new buffer, partial damage.
    fn commit_partial(&mut self, qh: &QueueHandle<Self>) {
        let Some(surface) = self.surface.as_ref() else {
            return;
        };
        let Some(shm) = self.shm.as_ref() else { return };
        let (w, h) = (WIDTH, HEIGHT);
        let size = (w * h * 4) as usize;
        let path = "/dev/shm/sora-test-client-partial.bin".to_string();
        let Ok(file) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
        else {
            return;
        };
        if file.set_len(size as u64).is_err() {
            return;
        }
        let Ok(mut mmap) = (unsafe { memmap2::MmapMut::map_mut(&file) }) else {
            return;
        };
        for px in mmap.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0x00, 0xff, 0x00, 0xff]); // opaque green
        }
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
        pool.destroy();
        surface.damage(0, 0, WIDTH, 30);
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        eprintln!("test-client: partial commit {w}x{h} green, damage top 30px");
        drop(mmap);
        let _ = std::fs::remove_file(&path);
    }

    // Probe #2: rotate through several same-size buffers like foot does.
    fn commit_rotation(&mut self, qh: &QueueHandle<Self>) {
        let Some(surface) = self.surface.as_ref() else {
            return;
        };
        for round in 0..5 {
            let color = [0xffu8, [0x00, 0x00, 0x00, 0x00][round % 4], 0x00, 0xff];
            let size = (WIDTH * HEIGHT * 4) as usize;
            let path = format!("/dev/shm/sora-test-client-rot-{round}.bin");
            let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&path)
            else {
                continue;
            };
            if file.set_len(size as u64).is_err() {
                continue;
            }
            let Ok(mut mmap) = (unsafe { memmap2::MmapMut::map_mut(&file) }) else {
                continue;
            };
            for px in mmap.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&color);
            }
            let Some(shm) = self.shm.as_ref() else { return };
            let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
            let buffer = pool.create_buffer(
                0,
                WIDTH,
                HEIGHT,
                WIDTH * 4,
                wl_shm::Format::Argb8888,
                qh,
                (),
            );
            pool.destroy();
            surface.damage(0, 0, WIDTH, HEIGHT);
            surface.attach(Some(&buffer), 0, 0);
            surface.commit();
            eprintln!("test-client: rotation commit {round} color={color:02x?}");
            drop(mmap);
            let _ = std::fs::remove_file(&path);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Client {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    ));
                }
                "wl_subcompositor" => {
                    state.subcompositor =
                        Some(registry.bind::<wl_subcompositor::WlSubcompositor, _, _>(
                            name,
                            version,
                            qh,
                            (),
                        ));
                }
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(2),
                        qh,
                        (),
                    ));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Client {
    fn event(
        _state: &mut Self,
        proxy: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            proxy.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for Client {
    fn event(
        state: &mut Self,
        proxy: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial, .. } = event {
            proxy.ack_configure(serial);
            state.commit_once();
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &xdg_toplevel::XdgToplevel,
        _event: xdg_toplevel::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm::WlShm, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm::WlShm,
        _event: wl_shm::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_shm_pool::WlShmPool,
        _event: wl_shm_pool::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_buffer::WlBuffer,
        _event: wl_buffer::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_subcompositor::WlSubcompositor, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_subcompositor::WlSubcompositor,
        _event: wl_subcompositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_subsurface::WlSubsurface, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_subsurface::WlSubsurface,
        _event: wl_subsurface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for Client {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

// ── ext-session-lock test mode (--lock) ─────────────────────────────
//
// Protocol-compliant lock client: lock the session, wait for the first
// configure, ack it, commit one solid buffer, hold the lock screen for
// inspection, then unlock_and_destroy. Verifies the compositor side of
// ext-session-lock-v1 (clients that commit before acking get killed by
// smithay, so this client follows the protocol strictly).

/// Solid ARGB8888 buffer of the given size via a shm pool.
fn solid_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<LockClient>,
    w: u32,
    h: u32,
    rgba: [u8; 4],
    tag: &str,
) -> Option<wl_buffer::WlBuffer> {
    let size = (w as usize) * (h as usize) * 4;
    let path = format!("/dev/shm/sora-lock-client-{tag}.bin");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .ok()?;
    file.set_len(size as u64).ok()?;
    let mut mmap = unsafe { memmap2::MmapMut::map_mut(&file) }.ok()?;
    for px in mmap.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&rgba);
    }
    let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
    let buffer = pool.create_buffer(
        0,
        w as i32,
        h as i32,
        w as i32 * 4,
        wl_shm::Format::Argb8888,
        qh,
        (),
    );
    pool.destroy();
    drop(mmap);
    let _ = std::fs::remove_file(&path);
    Some(buffer)
}

#[derive(Default)]
struct LockClient {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    manager: Option<ExtSessionLockManagerV1>,
    lock: Option<ExtSessionLockV1>,
    output: Option<wl_output::WlOutput>,
    surface: Option<wl_surface::WlSurface>,
    buffer: Option<wl_buffer::WlBuffer>,
    configured: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for LockClient {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "wl_output" if state.output.is_none() => {
                    state.output = Some(registry.bind::<wl_output::WlOutput, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                "ext_session_lock_manager_v1" => {
                    state.manager =
                        Some(registry.bind::<ExtSessionLockManagerV1, _, _>(name, version, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for LockClient {
    fn event(
        _state: &mut Self,
        _proxy: &wl_output::WlOutput,
        _event: wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

macro_rules! empty_dispatch {
    ($ty:ty, $event:ty) => {
        impl Dispatch<$ty, ()> for LockClient {
            fn event(
                _state: &mut Self,
                _proxy: &$ty,
                _event: $event,
                _data: &(),
                _conn: &Connection,
                _qh: &QueueHandle<Self>,
            ) {
            }
        }
    };
}

empty_dispatch!(wl_shm::WlShm, wl_shm::Event);
empty_dispatch!(wl_shm_pool::WlShmPool, wl_shm_pool::Event);
empty_dispatch!(wl_buffer::WlBuffer, wl_buffer::Event);
empty_dispatch!(wl_compositor::WlCompositor, wl_compositor::Event);
empty_dispatch!(wl_surface::WlSurface, wl_surface::Event);

impl Dispatch<ExtSessionLockManagerV1, ()> for LockClient {
    fn event(
        _state: &mut Self,
        _proxy: &ExtSessionLockManagerV1,
        _event: ext_session_lock_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtSessionLockV1, ()> for LockClient {
    fn event(
        state: &mut Self,
        _proxy: &ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => {
                eprintln!("lock client: locked event");
                let (Some(lock), Some(compositor), Some(output)) = (
                    state.lock.clone(),
                    state.compositor.clone(),
                    state.output.clone(),
                ) else {
                    eprintln!("lock client: missing lock/compositor/output");
                    return;
                };
                // Do not commit here: the protocol forbids committing the
                // lock surface before the first configure ack.
                let surface = compositor.create_surface(qh, ());
                lock.get_lock_surface(&surface, &output, qh, ());
                state.surface = Some(surface);
                eprintln!("lock client: get_lock_surface sent");
            }
            ext_session_lock_v1::Event::Finished => {}
            _ => {}
        }
    }
}

impl Dispatch<ExtSessionLockSurfaceV1, ()> for LockClient {
    fn event(
        state: &mut Self,
        _proxy: &ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            {
                if state.configured {
                    return;
                }
                let Some(shm) = state.shm.clone() else {
                    return;
                };
                // Teal lock screen, easy to spot against sora's dark clear.
                let Some(buffer) =
                    solid_buffer(&shm, qh, width, height, [0xff, 0x00, 0x80, 0x80], "lock")
                else {
                    return;
                };
                state.buffer = Some(buffer.clone());
                _proxy.ack_configure(serial);
                if let Some(surface) = state.surface.as_ref() {
                    surface.attach(Some(&buffer), 0, 0);
                    surface.commit();
                    state.configured = true;
                    eprintln!("lock client: committed {width}x{height} lock buffer");
                }
            }
        }
    }
}

// ── ext-foreign-toplevel-list probe (--toplevels) ───────────────────
//
// Binds the manager and prints every toplevel title/app_id seen for a few
// seconds. Verifies the compositor's foreign-toplevel delivery, including
// the replay of windows that were mapped before the client connected.

#[derive(Default)]
struct ToplevelClient {
    manager: Option<ExtForeignToplevelListV1>,
    handles: Vec<ExtForeignToplevelHandleV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for ToplevelClient {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == "ext_foreign_toplevel_list_v1"
        {
            state.manager =
                Some(registry.bind::<ExtForeignToplevelListV1, _, _>(name, version, qh, ()));
        }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for ToplevelClient {
    fn event(
        state: &mut Self,
        _proxy: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } => {
                eprintln!("toplevel probe: toplevel event");
                state.handles.push(toplevel);
            }
            ext_foreign_toplevel_list_v1::Event::Finished => {
                eprintln!("toplevel probe: manager finished");
            }
            _ => {}
        }
    }

    // The manager's toplevel event creates child handle objects.
    wayland_client::event_created_child!(ToplevelClient, ExtForeignToplevelListV1, [
        0 => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for ToplevelClient {
    fn event(
        _state: &mut Self,
        _proxy: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_foreign_toplevel_handle_v1::Event::Title { title } => {
                eprintln!("toplevel probe: title = {title:?}");
            }
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                eprintln!("toplevel probe: app_id = {app_id:?}");
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                eprintln!("toplevel probe: closed");
            }
            _ => {}
        }
    }
}

fn run_toplevels() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut state = ToplevelClient::default();
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let _registry = conn.display().get_registry::<(), _>(&qh, ());
    event_queue.roundtrip(&mut state)?;
    if state.manager.is_none() {
        eprintln!("toplevel probe: no ext_foreign_toplevel_list_v1 global");
        return Ok(());
    }
    // The manager bind queued during dispatch is not sent until a flush.
    event_queue.flush()?;
    event_queue.roundtrip(&mut state)?;

    for _ in 0..60 {
        event_queue.dispatch_pending(&mut state)?;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    eprintln!("toplevel probe: done, handles = {}", state.handles.len());
    Ok(())
}

// ── idle-inhibit probe (--inhibit) ──────────────────────────────
//
// Creates an idle inhibitor on a dummy surface, holds it for a couple of
// seconds and destroys it; the compositor should log add/remove.

#[derive(Default)]
struct InhibitClient {
    compositor: Option<wl_compositor::WlCompositor>,
    manager: Option<ZwpIdleInhibitManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for InhibitClient {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    ));
                }
                "zwp_idle_inhibit_manager_v1" => {
                    state.manager =
                        Some(registry.bind::<ZwpIdleInhibitManagerV1, _, _>(name, version, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for InhibitClient {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpIdleInhibitManagerV1, ()> for InhibitClient {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpIdleInhibitManagerV1,
        _event: zwp_idle_inhibit_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpIdleInhibitorV1, ()> for InhibitClient {
    fn event(
        _state: &mut Self,
        _proxy: &ZwpIdleInhibitorV1,
        _event: zwp_idle_inhibitor_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for InhibitClient {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

fn run_inhibit() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut state = InhibitClient::default();
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let _registry = conn.display().get_registry::<(), _>(&qh, ());
    event_queue.roundtrip(&mut state)?;
    // Binds queued during dispatch are not sent until a flush.
    event_queue.flush()?;
    event_queue.roundtrip(&mut state)?;
    let (Some(compositor), Some(manager)) = (state.compositor.clone(), state.manager.clone())
    else {
        eprintln!("inhibit probe: missing wl_compositor/zwp_idle_inhibit_manager_v1");
        return Ok(());
    };

    let surface = compositor.create_surface(&qh, ());
    let inhibitor = manager.create_inhibitor(&surface, &qh, ());
    event_queue.roundtrip(&mut state)?;
    eprintln!("inhibit probe: inhibitor created, holding 2 s");
    std::thread::sleep(std::time::Duration::from_secs(2));
    inhibitor.destroy();
    event_queue.roundtrip(&mut state)?;
    eprintln!("inhibit probe: inhibitor destroyed");
    Ok(())
}

fn run_lock() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut state = LockClient::default();
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let _registry = conn.display().get_registry::<(), _>(&qh, ());
    event_queue.roundtrip(&mut state)?;

    let Some(manager) = state.manager.clone() else {
        eprintln!("lock client: compositor has no ext_session_lock_manager_v1");
        return Ok(());
    };
    // The lock request carries a new_id: keep the returned proxy so its
    // events dispatch to this state and we can send requests on it.
    state.lock = Some(manager.lock(&qh, ()));
    // Locked -> get_lock_surface -> configure -> ack -> commit.
    event_queue.roundtrip(&mut state)?;
    event_queue.roundtrip(&mut state)?;
    if !state.configured {
        eprintln!("lock client: never got a configure");
        return Ok(());
    }
    // Requests queued inside event handlers are not sent until the next
    // flush: push the commit now so the lock screen is up during the hold.
    event_queue.flush()?;
    event_queue.roundtrip(&mut state)?;

    // Hold the lock screen so it can be inspected from the test script.
    std::thread::sleep(std::time::Duration::from_secs(5));
    if let Some(lock) = state.lock.clone() {
        lock.unlock_and_destroy();
        event_queue.roundtrip(&mut state)?;
        eprintln!("lock client: unlock_and_destroy sent");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|arg| arg == "--lock") {
        return run_lock();
    }
    if std::env::args().any(|arg| arg == "--toplevels") {
        return run_toplevels();
    }
    if std::env::args().any(|arg| arg == "--inhibit") {
        return run_inhibit();
    }
    let conn = Connection::connect_to_env()?;
    let mut state = Client::default();
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let _registry = conn.display().get_registry::<(), _>(&qh, ());
    event_queue.roundtrip(&mut state)?;

    state.buffer = state.make_buffer(&qh);
    let surface = state.compositor.as_ref().unwrap().create_surface(&qh, ());
    let xs = state
        .wm_base
        .as_ref()
        .unwrap()
        .get_xdg_surface(&surface, &qh, ());
    state.surface = Some(surface);
    xs.get_toplevel(&qh, ());
    event_queue.roundtrip(&mut state)?;

    // Probe #7: one subsurface child (like foot's CSD frame surfaces).
    let parent_surface = state.surface.as_ref().unwrap().clone();
    let child = state.compositor.as_ref().unwrap().create_surface(&qh, ());
    let subsurface =
        state
            .subcompositor
            .as_ref()
            .unwrap()
            .get_subsurface(&child, &parent_surface, &qh, ());
    subsurface.set_position(50, 50);
    state.subsurface = Some(subsurface);
    state.child_buffer = state.make_child_buffer(&qh);
    state.child = Some(child);
    event_queue.roundtrip(&mut state)?;

    state.commit_once();
    event_queue.roundtrip(&mut state)?;
    state.commit_rotation(&qh);
    event_queue.roundtrip(&mut state)?;
    state.commit_resize(&qh, 400, 300);
    event_queue.roundtrip(&mut state)?;
    state.commit_partial(&qh);
    event_queue.roundtrip(&mut state)?;
    eprintln!("test-client: running");

    loop {
        event_queue.blocking_dispatch(&mut state)?;
    }
}
