//! The night light: a warmer picture in the evening. The finished frame goes
//! through one more shader pass while it is on, so screenshots keep the true
//! colours and it also works in a nested window.

use sora_config::{minutes_now, parse_time};

use crate::state::Sora;

pub const COLDEST: u32 = 6500;
pub const WARMEST: u32 = 1800;
/// Kelvin per second while it fades: soft, but over before one gets impatient.
const SPEED: f64 = 2500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    On,
    /// On between `from` and `to`.
    Auto,
}

impl Mode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "off" => Some(Self::Off),
            "on" => Some(Self::On),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightConfig {
    pub mode: Mode,
    /// Kelvin; less is warmer.
    pub temperature: u32,
    /// Minutes since midnight.
    pub from: u32,
    pub to: u32,
}

impl Default for NightConfig {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            temperature: 4000,
            from: 21 * 60,
            to: 7 * 60,
        }
    }
}

impl NightConfig {
    pub fn parse(table: &dyn toml_edit::TableLike) -> Self {
        let mut config = Self::default();
        let text = |key: &str| table.get(key).and_then(|v| v.as_str());
        if let Some(name) = text("mode") {
            match Mode::parse(name) {
                Some(mode) => config.mode = mode,
                None => tracing::warn!(name, "config: unknown night_light mode"),
            }
        }
        if let Some(kelvin) = table.get("temperature").and_then(|v| v.as_integer()) {
            config.temperature = kelvin.clamp(WARMEST as i64, COLDEST as i64) as u32;
        }
        for (key, field) in [("from", &mut config.from), ("to", &mut config.to)] {
            if let Some(value) = text(key) {
                match parse_time(value) {
                    Some(minutes) => *field = minutes,
                    None => tracing::warn!(key, value, "config: night_light needs HH:MM"),
                }
            }
        }
        config
    }

    /// Whether it is on at this minute of the day.
    fn on_at(&self, mode: Mode, now: u32) -> bool {
        match mode {
            Mode::Off => false,
            Mode::On => true,
            Mode::Auto if self.from <= self.to => (self.from..self.to).contains(&now),
            Mode::Auto => now >= self.from || now < self.to,
        }
    }
}

pub struct Night {
    /// Chosen at runtime, until the setting changes.
    pub chosen: Option<Mode>,
    /// Kelvin on the screen now.
    kelvin: f64,
    pub on: bool,
}

impl Default for Night {
    fn default() -> Self {
        Self {
            chosen: None,
            kelvin: COLDEST as f64,
            on: false,
        }
    }
}

/// How much of red, green and blue is left at a colour temperature: the usual
/// approximation of a black body (Tanner Helland), 1 for all at 6500 K.
pub fn white(kelvin: f64) -> [f32; 3] {
    let t = kelvin.clamp(1000.0, COLDEST as f64) / 100.0;
    let green = |t: f64| 99.470_802_586_1 * t.ln() - 161.119_568_166_1;
    let blue = |t: f64| 138.517_731_223_1 * (t - 10.0).max(1e-3).ln() - 305.044_792_730_7;
    let full = COLDEST as f64 / 100.0;
    let share = |now: f64, full: f64| (now / full).clamp(0.0, 1.0) as f32;
    [
        1.0,
        share(green(t), green(full)),
        share(blue(t), blue(full)),
    ]
}

impl Sora {
    pub fn night_mode(&self) -> Mode {
        self.night.chosen.unwrap_or(self.config.night.mode)
    }

    /// For subscribers: the mode, whether it is on, and its temperature.
    pub fn night_line(&self) -> String {
        format!(
            "nightlight mode={} on={} temperature={}",
            self.night_mode().name(),
            self.night.on,
            self.config.night.temperature
        )
    }

    pub fn tick_night(&mut self) {
        self.tick_night_at(minutes_now());
    }

    fn tick_night_at(&mut self, now: u32) {
        let config = self.config.night;
        // What was switched by hand in the evening holds until the morning.
        if config.mode == Mode::Auto
            && self.night.chosen
                == Some(if config.on_at(Mode::Auto, now) {
                    Mode::On
                } else {
                    Mode::Off
                })
        {
            self.night.chosen = None;
        }
        self.night.on = config.on_at(self.night_mode(), now);
    }

    fn night_target(&self) -> f64 {
        match self.night.on {
            true => self.config.night.temperature as f64,
            false => COLDEST as f64,
        }
    }

    pub fn night_fading(&self) -> bool {
        self.night.kelvin != self.night_target()
    }

    pub fn step_night(&mut self, dt: f64) {
        if self.night_fading() {
            let way = self.night_target() - self.night.kelvin;
            self.night.kelvin += way.clamp(-SPEED * dt, SPEED * dt);
            self.full_damage = true;
        }
    }

    /// What the finished picture is multiplied with. `None`: nothing to do.
    pub fn night_tint(&self) -> Option<[f32; 3]> {
        (self.night.kelvin < COLDEST as f64).then(|| white(self.night.kelvin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    #[test]
    fn auto_reaches_over_midnight() {
        let config = NightConfig::default();
        let on = |hour: u32| config.on_at(Mode::Auto, hour * 60);
        assert_eq!(
            [20, 21, 0, 6, 7, 12].map(on),
            [false, true, true, true, false, false]
        );
        let day = NightConfig {
            from: 60,
            to: 120,
            ..config
        };
        assert!(day.on_at(Mode::Auto, 60) && !day.on_at(Mode::Auto, 120));
    }

    #[test]
    fn warmer_means_less_blue_and_never_less_red() {
        assert_eq!(white(6500.0), [1.0, 1.0, 1.0]);
        let (warm, warmer) = (white(4000.0), white(2500.0));
        assert!(warm[2] < warm[1] && warm[1] < 1.0 && warmer[2] < warm[2]);
        assert!(white(0.0).iter().all(|part| part.is_finite()));
    }

    #[test]
    fn mistakes_keep_the_defaults() {
        let doc: toml_edit::DocumentMut =
            "mode = \"moon\"\ntemperature = 1\nfrom = \"25:00\"\nto = \"6:30\""
                .parse()
                .unwrap();
        let config = NightConfig::parse(doc.as_table());
        let expected = NightConfig {
            temperature: WARMEST,
            to: 390,
            ..Default::default()
        };
        assert_eq!(config, expected);
    }

    #[test]
    fn switched_off_by_hand_it_comes_back_the_next_evening() {
        let mut server = TestServer::new();
        let state = &mut server.state;
        state.config.night.mode = Mode::Auto;
        let mut at = |chosen: Option<Mode>, hour: u32| {
            state.night.chosen = chosen.or(state.night.chosen);
            state.tick_night_at(hour * 60);
            state.night.on
        };
        assert!(at(None, 22));
        assert!(!at(Some(Mode::Off), 22));
        assert!(!at(None, 23));
        assert!(!at(None, 9));
        assert!(at(None, 22));
    }

    #[test]
    fn it_fades_in_and_out_and_then_rests() {
        let mut server = TestServer::new();
        let state = &mut server.state;
        state.night.chosen = Some(Mode::On);
        state.tick_night();
        assert!(state.night_fading() && state.night_tint().is_none());
        state.step_night(0.1);
        assert!(state.night_tint().is_some());
        for _ in 0..20 {
            state.step_night(0.1);
        }
        assert!(!state.night_fading());
        state.night.chosen = Some(Mode::Off);
        state.tick_night();
        for _ in 0..20 {
            state.step_night(0.1);
        }
        assert!(!state.night_fading() && state.night_tint().is_none());
    }
}
