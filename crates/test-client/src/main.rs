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
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
