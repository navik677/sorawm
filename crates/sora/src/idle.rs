//! What happens while nobody uses the computer: `[idle]` locks the session,
//! turns the screen off and suspends. Programs that ask for it (a video player)
//! and `awake on` hold all of it back.

use std::time::{Duration, Instant};

use crate::state::Sora;

/// Seconds without input; 0 = never.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IdleConfig {
    pub lock: u32,
    pub screen_off: u32,
    /// Instead of `screen_off` while the session is locked.
    pub screen_off_locked: u32,
    pub suspend: u32,
    /// Suspend while plugged in as well.
    pub suspend_on_ac: bool,
}

impl IdleConfig {
    pub fn parse(table: &dyn toml_edit::TableLike) -> Self {
        // A session that locks while its owner blinks could not be repaired.
        let seconds = |key: &str| match table.get(key).and_then(|v| v.as_integer()) {
            Some(value) if value > 0 => value.clamp(10, 24 * 3600) as u32,
            _ => 0,
        };
        Self {
            lock: seconds("lock"),
            screen_off: seconds("screen_off"),
            screen_off_locked: seconds("screen_off_locked"),
            suspend: seconds("suspend"),
            suspend_on_ac: table
                .get("suspend_on_ac")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Lock,
    ScreenOff,
    Suspend,
}

pub struct Idle {
    last_input: Instant,
    /// `awake on`: nothing below happens by itself.
    pub awake: bool,
    screen_off: bool,
    /// Done since the last input: each once.
    locked: bool,
    suspended: bool,
}

impl Default for Idle {
    fn default() -> Self {
        Self {
            last_input: Instant::now(),
            awake: false,
            screen_off: false,
            locked: false,
            suspended: false,
        }
    }
}

impl Idle {
    /// Starts to count again.
    fn reset(&mut self, now: Instant) {
        self.last_input = now;
        self.locked = false;
        self.suspended = false;
    }

    /// What is due after `idle` without input, first things first.
    fn due(&self, config: &IdleConfig, idle: Duration, locked: bool) -> Vec<Step> {
        let after = |seconds: u32| seconds > 0 && idle >= Duration::from_secs(seconds as u64);
        let screen = match config.screen_off_locked {
            0 => config.screen_off,
            seconds if locked => seconds,
            _ => config.screen_off,
        };
        let mut due = Vec::new();
        if after(config.lock) && !locked && !self.locked {
            due.push(Step::Lock);
        }
        if after(screen) && !self.screen_off {
            due.push(Step::ScreenOff);
        }
        if after(config.suspend) && !self.suspended {
            due.push(Step::Suspend);
        }
        due
    }
}

/// Whether a charger is connected. Computers without a battery count as plugged in.
fn plugged_in() -> bool {
    let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
        return true;
    };
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let mut battery = false;
    for supply in supplies.flatten() {
        let path = supply.path();
        match read(path.join("type")).trim() {
            // Mice and headsets have batteries too.
            "Battery" => battery |= read(path.join("scope")).trim() != "Device",
            _ if read(path.join("online")).trim() == "1" => return true,
            _ => {}
        }
    }
    !battery
}

impl Sora {
    pub fn screen_off(&self) -> bool {
        self.idle.screen_off
    }

    pub fn set_screen_off(&mut self, off: bool) {
        if self.idle.screen_off == off {
            return;
        }
        tracing::info!(off, "screen");
        self.idle.screen_off = off;
        self.full_damage = true;
    }

    /// The user is there: the screen comes on and everything counts anew.
    pub(crate) fn idle_activity(&mut self) {
        self.idle.reset(Instant::now());
        self.set_screen_off(false);
    }

    pub fn set_awake(&mut self, awake: bool) {
        self.idle.awake = awake;
        self.idle.reset(Instant::now());
    }

    /// Called from the compositor tick, at least once a second.
    pub fn tick_idle(&mut self, inhibited: bool) {
        let now = Instant::now();
        if inhibited || self.idle.awake || self.game_mode {
            // The time starts once the film is over. A screen that is already off
            // stays off: a page in the background must not light up the room.
            self.idle.reset(now);
            return;
        }
        let idle = now.saturating_duration_since(self.idle.last_input);
        let config = self.config.idle;
        for step in self.idle.due(&config, idle, self.locked) {
            match step {
                Step::Lock => {
                    self.idle.locked = true;
                    if let Err(reason) = self.start_locker() {
                        tracing::warn!(reason, "idle: not locked");
                    }
                }
                Step::ScreenOff => self.set_screen_off(true),
                Step::Suspend => {
                    self.idle.suspended = true;
                    if self.nested || (!config.suspend_on_ac && plugged_in()) {
                        continue;
                    }
                    tracing::info!("idle: suspending");
                    crate::input::spawn_command(
                        "exec systemctl suspend",
                        &self.wayland_display,
                        self.x_display,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    const CONFIG: IdleConfig = IdleConfig {
        lock: 60,
        screen_off: 90,
        screen_off_locked: 20,
        suspend: 120,
        suspend_on_ac: false,
    };

    #[test]
    fn steps_come_one_after_another_and_once() {
        let mut idle = Idle::default();
        let due =
            |idle: &Idle, seconds, locked| idle.due(&CONFIG, Duration::from_secs(seconds), locked);
        assert_eq!(due(&idle, 59, false), []);
        assert_eq!(due(&idle, 60, false), [Step::Lock]);
        idle.locked = true;
        // The locker may have failed; nobody starts it every second.
        assert_eq!(due(&idle, 70, false), []);
        assert_eq!(due(&idle, 70, true), [Step::ScreenOff]);
        idle.screen_off = true;
        assert_eq!(due(&idle, 120, true), [Step::Suspend]);
        idle.suspended = true;
        assert_eq!(due(&idle, 9000, true), []);
        idle.reset(Instant::now());
        assert_eq!(due(&idle, 60, false), [Step::Lock]);
        let never = IdleConfig::default();
        assert_eq!(Idle::default().due(&never, Duration::MAX, false), []);
    }

    #[test]
    fn input_turns_the_screen_on_and_a_film_keeps_it_on() {
        let mut server = TestServer::new();
        server.state.config.idle = IdleConfig {
            screen_off: 10,
            ..Default::default()
        };
        let Some(long_ago) = Instant::now().checked_sub(Duration::from_secs(11)) else {
            return;
        };
        server.state.idle.last_input = long_ago;
        server.state.tick_idle(true);
        assert!(!server.state.screen_off());
        server.state.idle.last_input = long_ago;
        server.state.tick_idle(false);
        assert!(server.state.screen_off());
        server.state.mark_activity();
        assert!(!server.state.screen_off());
        server.state.set_awake(true);
        server.state.idle.last_input = long_ago;
        server.state.tick_idle(false);
        assert!(!server.state.screen_off());
        // A game holds it back too, and leaves what the user chose alone.
        server.state.set_awake(false);
        server.state.game_mode = true;
        server.state.idle.last_input = long_ago;
        server.state.tick_idle(false);
        assert!(!server.state.screen_off());
        assert!(!server.state.idle.awake);
    }

    #[test]
    fn times_too_short_to_react_to_are_not_used() {
        let doc: toml_edit::DocumentMut = "lock = 1\nsuspend = -5\nscreen_off = 0".parse().unwrap();
        let config = IdleConfig::parse(doc.as_table());
        assert_eq!((config.lock, config.suspend, config.screen_off), (10, 0, 0));
    }
}
