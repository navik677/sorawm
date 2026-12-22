//! Light and dark, and which of them it is now.

use chrono::Timelike;
use toml_edit::{DocumentMut, Value};

use crate::get;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Light,
    Dark,
}

impl Scheme {
    pub fn name(self) -> &'static str {
        match self {
            Scheme::Light => "light",
            Scheme::Dark => "dark",
        }
    }
}

/// `[appearance] theme_mode`. Times are minutes since midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    Auto { day: u32, night: u32 },
}

const DAY: u32 = 8 * 60;
const NIGHT: u32 = 20 * 60;

impl ThemeMode {
    /// `None` when the config does not say anything (or nothing known): then
    /// colours follow the wallpaper and other programs are left alone.
    pub fn of(doc: &DocumentMut) -> Option<Self> {
        let item = |key: &str| get(doc, &format!("appearance.{key}"));
        // Without quotes `20:00` is a time, which is as good.
        let text = |key: &str| match item(key)?.as_value()? {
            Value::String(text) => Some(text.value().clone()),
            Value::Datetime(time) => Some(time.value().to_string()),
            _ => None,
        };
        match text("theme_mode")?.as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            "auto" => {
                let time = |key, default| text(key).and_then(|t| parse_time(&t)).unwrap_or(default);
                let (day, night) = (time("day_start", DAY), time("night_start", NIGHT));
                // No day at all, or no night, is a mistake.
                Some(if day == night {
                    ThemeMode::Auto {
                        day: DAY,
                        night: NIGHT,
                    }
                } else {
                    ThemeMode::Auto { day, night }
                })
            }
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::Auto { .. } => "auto",
        }
    }

    pub fn scheme_at(self, minute: u32) -> Scheme {
        let light = match self {
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
            ThemeMode::Auto { day, night } if day < night => (day..night).contains(&minute),
            // For those who live at night.
            ThemeMode::Auto { day, night } => minute >= day || minute < night,
        };
        if light { Scheme::Light } else { Scheme::Dark }
    }

    pub fn now(self) -> Scheme {
        self.scheme_at(minutes_now())
    }
}

/// Minutes since midnight, local time.
pub fn minutes_now() -> u32 {
    let time = chrono::Local::now();
    time.hour() * 60 + time.minute()
}

/// `HH:MM`, also with seconds
pub fn parse_time(text: &str) -> Option<u32> {
    let mut parts = text.trim().split(':');
    let (hours, minutes) = (parts.next()?, parts.next()?);
    let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(text: &str) -> Option<ThemeMode> {
        ThemeMode::of(&format!("[appearance]\n{text}").parse().unwrap())
    }

    #[test]
    fn modes_are_read_from_the_config() {
        assert_eq!(mode(""), None);
        assert_eq!(mode("theme_mode = \"pink\""), None);
        assert_eq!(mode("theme_mode = \"light\""), Some(ThemeMode::Light));
        let auto = |day, night| Some(ThemeMode::Auto { day, night });
        assert_eq!(mode("theme_mode = \"auto\""), auto(480, 1200));
        assert_eq!(
            mode("theme_mode = \"auto\"\nday_start = \"6:30\"\nnight_start = \"25:00\""),
            auto(390, 1200)
        );
        assert_eq!(
            mode("theme_mode = \"auto\"\nday_start = 07:15:00\nnight_start = 21:00:00"),
            auto(435, 1260)
        );
        assert_eq!(
            mode("theme_mode = \"auto\"\nday_start = \"09:00\"\nnight_start = \"09:00\""),
            auto(480, 1200)
        );
    }

    #[test]
    fn auto_changes_exactly_at_its_times() {
        let auto = |day, night| ThemeMode::Auto { day, night };
        for (minute, scheme) in [
            (0, Scheme::Dark),
            (479, Scheme::Dark),
            (480, Scheme::Light),
            (1199, Scheme::Light),
            (1200, Scheme::Dark),
            (1439, Scheme::Dark),
        ] {
            assert_eq!(auto(480, 1200).scheme_at(minute), scheme, "{minute}");
        }
        // Day from 20:00 to 02:00.
        for (minute, scheme) in [
            (0, Scheme::Light),
            (120, Scheme::Dark),
            (1200, Scheme::Light),
        ] {
            assert_eq!(auto(1200, 120).scheme_at(minute), scheme, "{minute}");
        }
    }
}
