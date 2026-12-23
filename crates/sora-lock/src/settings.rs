//! The `[lock]` section of sora's config. Every bad or missing value falls back
//! to its default: a typo must never keep the screen from locking.

use std::path::{Path, PathBuf};

use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `#rrggbb` or `#rrggbbaa`, like every other colour in the config.
    fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        let alpha = if hex.len() == 8 { byte(6)? } else { 255 };
        Some(Self::new(byte(0)?, byte(2)?, byte(4)?, alpha))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub show_clock: bool,
    pub show_date: bool,
    pub show_input: bool,
    pub show_layout: bool,
    pub show_status: bool,
    /// A known finger unlocks too, if the computer has a sensor.
    pub fingerprint: bool,
    /// Drawn alone, or until `picture` is loaded.
    pub background: Color,
    pub picture: Option<PathBuf>,
    /// `background` is set in the config.
    pub own_background: bool,
    pub text_color: Color,
    pub input_color: Color,
    pub accent_color: Color,
    pub error_color: Color,
    pub font: Option<String>,
    /// `None` follows the locale.
    pub language: Option<Lang>,
    /// Short layout codes from `[input.keyboard] layout`, by xkb group.
    pub layouts: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_clock: true,
            show_date: true,
            show_input: true,
            show_layout: true,
            show_status: true,
            fingerprint: true,
            background: Color::new(0x14, 0x16, 0x1c, 255),
            picture: None,
            own_background: false,
            text_color: Color::new(0xf2, 0xf2, 0xf5, 255),
            input_color: Color::new(0x0c, 0x0e, 0x12, 0xb8),
            accent_color: Color::new(0x4c, 0x8c, 0xff, 255),
            error_color: Color::new(0xff, 0x5c, 0x5c, 255),
            font: None,
            language: None,
            layouts: vec!["us".to_string()],
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let path = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|home| home.join(".config")))
            .map(|base| base.join("sora/config.toml"));
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap_or_default();
        let theme = path.as_ref().map(|path| path.with_file_name("theme.toml"));
        let mut settings = match path.as_deref().map(sora_config::read) {
            Some(Ok(layers)) => Self::from(&layers.merged, home.as_deref()),
            Some(Err(err)) => {
                eprintln!("sora-lock: config ignored: {err}");
                Self::default()
            }
            None => Self::default(),
        };
        settings.apply_theme(&theme.map(read).unwrap_or_default());
        settings
    }

    /// Takes over the colours of the wallpaper, and the wallpaper itself unless
    /// the config asks for another background.
    fn apply_theme(&mut self, theme: &str) {
        let Ok(theme) = theme.parse::<toml_edit::DocumentMut>() else {
            eprintln!("sora-lock: theme ignored");
            return;
        };
        let string = |section: &str, key: &str| theme.get(section)?.get(key)?.as_str();
        for (key, target) in [
            ("text_color", &mut self.text_color),
            ("input_color", &mut self.input_color),
            ("accent_color", &mut self.accent_color),
            ("error_color", &mut self.error_color),
        ] {
            if let Some(color) = string("lock", key).and_then(Color::parse) {
                *target = color;
            }
        }
        if !self.own_background {
            if let Some(color) = string("decoration", "background").and_then(Color::parse) {
                self.background = Color { a: 255, ..color };
            }
            self.picture = string("lock", "background").map(PathBuf::from);
        }
    }

    fn from(doc: &toml_edit::DocumentMut, home: Option<&Path>) -> Self {
        let mut settings = Self::default();
        if let Some(layout) = doc
            .get("input")
            .and_then(|input| input.get("keyboard"))
            .and_then(|keyboard| keyboard.get("layout"))
            .and_then(|layout| layout.as_str())
            .filter(|layout| !layout.trim().is_empty())
        {
            settings.layouts = layout.split(',').map(|l| l.trim().to_string()).collect();
        }
        let Some(lock) = doc.get("lock") else {
            return settings;
        };

        for (key, target) in [
            ("show_clock", &mut settings.show_clock),
            ("show_date", &mut settings.show_date),
            ("show_input", &mut settings.show_input),
            ("show_layout", &mut settings.show_layout),
            ("show_status", &mut settings.show_status),
            ("fingerprint", &mut settings.fingerprint),
        ] {
            match lock.get(key).map(|value| value.as_bool()) {
                Some(Some(value)) => *target = value,
                Some(None) => eprintln!("sora-lock: {key} must be true or false"),
                None => {}
            }
        }
        for (key, target) in [
            ("text_color", &mut settings.text_color),
            ("input_color", &mut settings.input_color),
            ("accent_color", &mut settings.accent_color),
            ("error_color", &mut settings.error_color),
        ] {
            match lock.get(key).map(|v| v.as_str().and_then(Color::parse)) {
                Some(Some(value)) => *target = value,
                Some(None) => eprintln!("sora-lock: {key} must look like \"#rrggbb\""),
                None => {}
            }
        }
        let string = |key: &str| {
            lock.get(key)
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };
        if let Some(background) = string("background") {
            if background.starts_with('#') {
                match Color::parse(background) {
                    // Nothing may shine through a lock screen.
                    Some(color) => {
                        settings.background = Color { a: 255, ..color };
                        settings.own_background = true;
                    }
                    None => eprintln!("sora-lock: invalid background colour"),
                }
            } else {
                settings.own_background = true;
                settings.picture = Some(match (background.strip_prefix("~/"), home) {
                    (Some(rest), Some(home)) => home.join(rest),
                    _ => PathBuf::from(background),
                });
            }
        }
        settings.font = string("font").map(str::to_string);
        if let Some(language) = string("language") {
            settings.language = Lang::from_locale(language);
            if settings.language.is_none() {
                eprintln!("sora-lock: unknown language {language}");
            }
        }
        settings
    }

    /// Text of the layout badge for an xkb group.
    pub fn layout_code(&self, group: u32) -> String {
        match self.layouts.get(group as usize) {
            Some(code) if !code.is_empty() => code.to_uppercase(),
            _ => format!("{}", group + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Settings {
        fn parse(text: &str, home: Option<&Path>) -> Self {
            Self::from(&text.parse().unwrap_or_default(), home)
        }
    }

    fn parse(text: &str) -> Settings {
        Settings::parse(text, Some(Path::new("/home/me")))
    }

    #[test]
    fn everything_is_shown_by_default() {
        let settings = parse("");
        assert_eq!(settings, Settings::default());
        assert!(settings.show_clock && settings.show_date && settings.show_input);
        assert!(settings.show_layout && settings.show_status);
    }

    #[test]
    fn every_element_has_its_own_switch() {
        let off = |key: &str| parse(&format!("[lock]\n{key} = false"));
        assert!(!off("show_clock").show_clock);
        assert!(!off("show_date").show_date);
        assert!(!off("show_input").show_input);
        assert!(!off("show_layout").show_layout);
        assert!(!off("show_status").show_status);
        assert!(!off("fingerprint").fingerprint);
        assert!(off("show_input").show_layout, "switches are independent");
    }

    #[test]
    fn bad_values_do_not_affect_the_others() {
        let settings = parse(
            "[lock]\nshow_clock = \"no\"\ntext_color = \"red\"\nlanguage = \"xx\"\n\
             show_date = false\naccent_color = \"#ff8000\"",
        );
        assert!(settings.show_clock && !settings.show_date);
        assert_eq!(settings.text_color, Settings::default().text_color);
        assert_eq!(settings.accent_color, Color::new(255, 128, 0, 255));
        assert_eq!(settings.language, None);
        assert_eq!(parse("[lock\nbroken"), Settings::default());
        assert_eq!(parse("lock = 3"), Settings::default());
        assert_eq!(Color::parse("#aéaaa"), None);
    }

    #[test]
    fn background_is_a_colour_or_a_picture() {
        let color = parse("[lock]\nbackground = \"#10203040\"");
        assert_eq!(color.background, Color::new(16, 32, 48, 255));
        assert_eq!(color.picture, None);
        let picture = parse("[lock]\nbackground = \"~/wall.jpg\"");
        assert_eq!(picture.picture, Some(PathBuf::from("/home/me/wall.jpg")));
    }

    #[test]
    fn theme_gives_colours_and_the_default_background() {
        let theme = "[decoration]\nbackground = \"#010203\"\n[lock]\nbackground = \"/w.png\"\n\
                     accent_color = \"#aabbcc\"\ntext_color = \"bad\"\nshow_clock = false";
        let themed = |config: &str| {
            let mut settings = parse(config);
            settings.apply_theme(theme);
            settings
        };
        let plain = themed("");
        assert_eq!(plain.picture, Some(PathBuf::from("/w.png")));
        assert_eq!(plain.background, Color::new(1, 2, 3, 255));
        assert_eq!(plain.accent_color, Color::new(0xaa, 0xbb, 0xcc, 255));
        assert_eq!(plain.text_color, Settings::default().text_color);
        assert!(plain.show_clock);

        let own = themed("[lock]\nbackground = \"#ffffff\"");
        assert_eq!((own.picture, own.background.r), (None, 255));
        let own = themed("[lock]\nbackground = \"/mine.png\"");
        assert_eq!(own.picture, Some(PathBuf::from("/mine.png")));

        let mut broken = parse("");
        broken.apply_theme("[lock");
        broken.apply_theme("");
        assert_eq!(broken, Settings::default());
    }

    #[test]
    fn layout_codes_come_from_the_keyboard_config() {
        let settings = parse("[input.keyboard]\nlayout = \"us, ua,ru\"");
        assert_eq!(settings.layout_code(0), "US");
        assert_eq!(settings.layout_code(1), "UA");
        assert_eq!(settings.layout_code(7), "8");
    }
}
