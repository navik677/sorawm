//! sora-lock: the lock screen that comes with sora.
//!
//! An ordinary `ext-session-lock-v1` client. The compositor keeps the session
//! locked if this program dies, so nothing here can unlock by accident.

mod auth;
mod draw;
mod entry;
mod i18n;
mod settings;

use std::{error::Error, process::ExitCode, time::Duration};

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_keyboard, delegate_output, delegate_registry, delegate_seat,
    delegate_session_lock, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            EventLoop, LoopHandle,
            channel::{Event as ChannelEvent, Sender, channel},
            timer::{TimeoutAction, Timer},
        },
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
    },
    session_lock::{
        SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface,
        SessionLockSurfaceConfigure,
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use tiny_skia::Pixmap;
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface},
};

use crate::{
    draw::{Painter, View},
    entry::{Entry, Key},
    i18n::Lang,
    settings::Settings,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("sora-lock: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Results of work done on other threads.
enum Done {
    Password(bool),
    /// A known one; others are not told.
    Finger,
    Picture(image::RgbImage),
}

struct Screen {
    lock_surface: SessionLockSurface,
    output: wl_output::WlOutput,
    /// Logical size, zero until the first configure.
    size: (u32, u32),
    scale: i32,
    /// The picture at the size of this output.
    backdrop: Option<Pixmap>,
}

struct Locker {
    conn: Connection,
    loop_handle: LoopHandle<'static, Self>,
    registry_state: RegistryState,
    compositor_state: CompositorState,
    output_state: OutputState,
    seat_state: SeatState,
    shm: Shm,
    pool: SlotPool,
    lock: Option<SessionLock>,
    screens: Vec<Screen>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    modifiers: Modifiers,
    layout: u32,
    settings: Settings,
    lang: Lang,
    painter: Painter,
    picture: Option<image::RgbImage>,
    entry: Entry,
    service: &'static str,
    user: String,
    done: Sender<Done>,
    /// What is on the screen now.
    shown: Option<View>,
    result: Option<Result<(), &'static str>>,
}

fn run() -> Result<(), Box<dyn Error>> {
    // Neither core dumps nor other processes of this user get the password.
    // SAFETY: a plain prctl without pointers.
    unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) };

    // Locking without a way to check the password would lock the user out.
    let service = auth::service().ok_or("no PAM service (install /etc/pam.d/sora-lock)")?;
    let user = auth::user().ok_or("cannot find out the user name")?;

    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<Locker>(&conn)?;
    let qh = queue.handle();
    let compositor_state = CompositorState::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let pool = SlotPool::new(1920 * 1080 * 4, &shm)?;

    // Lock before the slow parts (config, fonts, picture).
    let lock = SessionLockState::new(&globals, &qh).lock(&qh)?;
    conn.flush()?;

    let settings = Settings::load();
    let lang = settings.language.unwrap_or_else(Lang::from_env);
    let mut event_loop = EventLoop::<Locker>::try_new()?;
    let (done, results) = channel();
    if let Some(path) = settings.picture.clone() {
        let done = done.clone();
        std::thread::spawn(move || match image::open(&path) {
            Ok(picture) => drop(done.send(Done::Picture(picture.into_rgb8()))),
            Err(err) => eprintln!("sora-lock: {}: {err}", path.display()),
        });
    }

    if settings.fingerprint {
        let (done, user) = (done.clone(), user.clone());
        std::thread::spawn(move || {
            if auth::finger(&user) {
                let _ = done.send(Done::Finger);
            }
        });
    }

    let mut locker = Locker {
        conn: conn.clone(),
        loop_handle: event_loop.handle(),
        registry_state: RegistryState::new(&globals),
        compositor_state,
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        shm,
        pool,
        lock: Some(lock),
        screens: Vec::new(),
        keyboard: None,
        modifiers: Modifiers::default(),
        layout: 0,
        painter: Painter::new(lang),
        settings,
        lang,
        picture: None,
        entry: Entry::new(),
        service,
        user,
        done,
        shown: None,
        result: None,
    };

    let handle = event_loop.handle();
    WaylandSource::new(conn, queue).insert(handle.clone())?;
    handle.insert_source(results, |event, _, locker| match event {
        ChannelEvent::Msg(Done::Password(true) | Done::Finger) => locker.unlock(),
        ChannelEvent::Msg(Done::Password(false)) => locker.entry.rejected(),
        ChannelEvent::Msg(Done::Picture(picture)) => {
            locker.picture = Some(picture);
            for screen in &mut locker.screens {
                screen.backdrop = None;
            }
            locker.shown = None;
        }
        ChannelEvent::Closed => {}
    })?;
    // Wakes the loop for the clock. Longer sleeps would show a stale time
    // after a suspend, which the monotonic clock does not count.
    handle.insert_source(Timer::immediate(), |_, _, _| {
        TimeoutAction::ToDuration(Duration::from_secs(1))
    })?;

    while locker.result.is_none() {
        event_loop.dispatch(None, &mut locker)?;
        locker.redraw();
    }
    Ok(locker.result.unwrap_or(Ok(()))?)
}

impl Locker {
    fn unlock(&mut self) {
        if let Some(lock) = self.lock.take() {
            lock.unlock();
            // Leaving before the request arrived would look like a crash.
            let sent = self.conn.roundtrip();
            self.result = Some(sent.map(drop).map_err(|_| "connection lost on unlock"));
        }
    }

    fn key(&mut self, event: &KeyEvent, repeated: bool) {
        let key = match event.keysym {
            Keysym::Return | Keysym::KP_Enter | Keysym::ISO_Enter if repeated => return,
            Keysym::Return | Keysym::KP_Enter | Keysym::ISO_Enter => Key::Submit,
            Keysym::BackSpace if self.modifiers.ctrl => Key::Clear,
            Keysym::BackSpace => Key::Backspace,
            Keysym::Escape => Key::Clear,
            Keysym::u | Keysym::U if self.modifiers.ctrl => Key::Clear,
            _ if self.modifiers.ctrl || self.modifiers.alt || self.modifiers.logo => return,
            _ => Key::Text(event.utf8.as_deref().unwrap_or_default()),
        };
        let Some(password) = self.entry.key(key) else {
            return;
        };
        let (service, user, done) = (self.service, self.user.clone(), self.done.clone());
        let thread = std::thread::Builder::new()
            .name("pam".to_string())
            .spawn(move || {
                let _ = done.send(Done::Password(auth::check(service, &user, password)));
            });
        if thread.is_err() {
            self.entry.rejected();
        }
    }

    fn view(&self) -> View {
        // SAFETY: `localtime_r` only writes to the given struct.
        let now = unsafe {
            let seconds = libc::time(std::ptr::null_mut());
            let mut now: libc::tm = std::mem::zeroed();
            libc::localtime_r(&seconds, &mut now);
            now
        };
        View {
            clock: format!("{:02}:{:02}", now.tm_hour, now.tm_min),
            date: self.lang.date(
                now.tm_wday as usize,
                now.tm_mday as u32,
                now.tm_mon as usize,
            ),
            layout: self.settings.layout_code(self.layout),
            dots: self.entry.len(),
            caps_lock: self.modifiers.caps_lock,
            status: self.entry.status(),
        }
    }

    /// Draws every screen if anything visible has changed.
    fn redraw(&mut self) {
        let view = self.view();
        if self.lock.is_none() || self.shown.as_ref() == Some(&view) {
            return;
        }
        for index in 0..self.screens.len() {
            if let Err(err) = self.draw(index, &view) {
                eprintln!("sora-lock: drawing failed: {err}");
            }
        }
        self.shown = Some(view);
    }

    fn draw(&mut self, index: usize, view: &View) -> Result<(), Box<dyn Error>> {
        let screen = &mut self.screens[index];
        let scale = screen.scale.max(1);
        let (width, height) = (
            screen.size.0.saturating_mul(scale as u32),
            screen.size.1.saturating_mul(scale as u32),
        );
        if width == 0 || height == 0 {
            return Ok(());
        }
        if screen.backdrop.is_none()
            && let Some(picture) = &self.picture
        {
            screen.backdrop = draw::cover(picture, width, height);
        }
        let mut pixmap = Pixmap::new(width, height).ok_or("output too large")?;
        self.painter.render(
            &mut pixmap,
            scale as f32,
            screen.backdrop.as_ref(),
            &self.settings,
            self.lang,
            view,
        );

        let (buffer, canvas) = self.pool.create_buffer(
            i32::try_from(width)?,
            i32::try_from(height)?,
            i32::try_from(width * 4)?,
            wl_shm::Format::Xrgb8888,
        )?;
        for (to, from) in canvas
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(pixmap.pixels())
        {
            *to = [from.blue(), from.green(), from.red(), 255];
        }
        let surface = screen.lock_surface.wl_surface();
        surface.set_buffer_scale(scale);
        buffer.attach_to(surface)?;
        surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        surface.commit();
        Ok(())
    }

    fn add_screen(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(lock) = &self.lock else { return };
        if self.screens.iter().any(|screen| screen.output == output) {
            return;
        }
        let surface = self.compositor_state.create_surface(qh);
        let scale = self
            .output_state
            .info(&output)
            .map_or(1, |info| info.scale_factor);
        self.screens.push(Screen {
            lock_surface: lock.create_lock_surface(surface, &output, qh),
            output,
            size: (0, 0),
            scale,
            backdrop: None,
        });
    }
}

impl SessionLockHandler for Locker {
    fn locked(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: SessionLock) {
        for output in self.output_state.outputs().collect::<Vec<_>>() {
            self.add_screen(qh, output);
        }
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.result = Some(Err("the compositor refused to lock"));
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: SessionLockSurface,
        configure: SessionLockSurfaceConfigure,
        _serial: u32,
    ) {
        for screen in &mut self.screens {
            if screen.lock_surface.wl_surface() == surface.wl_surface() {
                screen.size = configure.new_size;
                screen.backdrop = None;
                self.shown = None;
            }
        }
    }
}

impl KeyboardHandler for Locker {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, false);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        layout: u32,
    ) {
        self.modifiers = modifiers;
        self.layout = layout;
    }
}

impl SeatHandler for Locker {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let keyboard = self.seat_state.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.loop_handle.clone(),
                Box::new(|locker, _, event| locker.key(&event, true)),
            );
            match keyboard {
                Ok(keyboard) => self.keyboard = Some(keyboard),
                Err(err) => eprintln!("sora-lock: no keyboard: {err}"),
            }
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
        {
            keyboard.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl OutputHandler for Locker {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // Before `locked` arrives no lock surface may be created.
        if self.lock.as_ref().is_some_and(SessionLock::is_locked) {
            self.add_screen(qh, output);
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.screens.retain(|screen| screen.output != output);
    }
}

impl CompositorHandler for Locker {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        scale: i32,
    ) {
        for screen in &mut self.screens {
            if screen.lock_surface.wl_surface() == surface && screen.scale != scale {
                screen.scale = scale;
                screen.backdrop = None;
                self.shown = None;
            }
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl ShmHandler for Locker {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Locker {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(Locker);
delegate_output!(Locker);
delegate_shm!(Locker);
delegate_seat!(Locker);
delegate_keyboard!(Locker);
delegate_session_lock!(Locker);
delegate_registry!(Locker);
