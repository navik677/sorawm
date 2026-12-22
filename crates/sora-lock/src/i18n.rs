//! Texts of the lock screen. Weekday and month names are kept here because the
//! C library only knows the locales that happen to be installed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Uk,
    Es,
    Ja,
    De,
    Fr,
    Pl,
}

pub struct Texts {
    pub password: &'static str,
    pub checking: &'static str,
    pub wrong: &'static str,
    pub caps_lock: &'static str,
    /// Sunday first, like `tm_wday`.
    weekdays: [&'static str; 7],
    /// In the form used next to a day number.
    months: [&'static str; 12],
}

impl Lang {
    /// Accepts `uk`, `uk_UA.UTF-8`, `uk-UA`.
    pub fn from_locale(locale: &str) -> Option<Self> {
        let code = locale.split(['_', '-', '.', '@']).next()?;
        Some(match code.to_ascii_lowercase().as_str() {
            "en" => Self::En,
            "uk" => Self::Uk,
            "es" => Self::Es,
            "ja" => Self::Ja,
            "de" => Self::De,
            "fr" => Self::Fr,
            "pl" => Self::Pl,
            _ => return None,
        })
    }

    /// The message language of the environment, English if it is not supported.
    pub fn from_env() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .and_then(|value| Self::from_locale(&value))
            .unwrap_or(Self::En)
    }

    /// Language tag for font selection (Han glyphs differ per language).
    pub fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Uk => "uk",
            Self::Es => "es",
            Self::Ja => "ja",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Pl => "pl",
        }
    }

    pub fn date(self, weekday: usize, day: u32, month: usize) -> String {
        let texts = self.texts();
        let weekday = texts.weekdays[weekday % 7];
        let name = texts.months[month % 12];
        match self {
            Self::En => format!("{weekday}, {name} {day}"),
            Self::Uk | Self::Pl => format!("{weekday}, {day} {name}"),
            Self::Es => format!("{weekday}, {day} de {name}"),
            Self::Ja => format!("{name}{day}日 {weekday}"),
            Self::De => format!("{weekday}, {day}. {name}"),
            Self::Fr if day == 1 => format!("{weekday} 1er {name}"),
            Self::Fr => format!("{weekday} {day} {name}"),
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::En => &EN,
            Self::Uk => &UK,
            Self::Es => &ES,
            Self::Ja => &JA,
            Self::De => &DE,
            Self::Fr => &FR,
            Self::Pl => &PL,
        }
    }
}

#[rustfmt::skip]
static EN: Texts = Texts {
    password: "Password",
    checking: "Checking…",
    wrong: "Wrong password",
    caps_lock: "Caps Lock is on",
    weekdays: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    months: ["January", "February", "March", "April", "May", "June", "July", "August",
        "September", "October", "November", "December"],
};
#[rustfmt::skip]
static UK: Texts = Texts {
    password: "Пароль",
    checking: "Перевірка…",
    wrong: "Неправильний пароль",
    caps_lock: "Caps Lock увімкнено",
    weekdays: ["неділя", "понеділок", "вівторок", "середа", "четвер", "п’ятниця", "субота"],
    months: ["січня", "лютого", "березня", "квітня", "травня", "червня", "липня", "серпня",
        "вересня", "жовтня", "листопада", "грудня"],
};
#[rustfmt::skip]
static ES: Texts = Texts {
    password: "Contraseña",
    checking: "Comprobando…",
    wrong: "Contraseña incorrecta",
    caps_lock: "Bloq Mayús activado",
    weekdays: ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
    months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto",
        "septiembre", "octubre", "noviembre", "diciembre"],
};
#[rustfmt::skip]
static JA: Texts = Texts {
    password: "パスワード",
    checking: "確認中…",
    wrong: "パスワードが違います",
    caps_lock: "Caps Lock がオンです",
    weekdays: ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
    months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
};
#[rustfmt::skip]
static DE: Texts = Texts {
    password: "Passwort",
    checking: "Wird geprüft…",
    wrong: "Falsches Passwort",
    caps_lock: "Feststelltaste ist aktiv",
    weekdays: ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"],
    months: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
        "September", "Oktober", "November", "Dezember"],
};
#[rustfmt::skip]
static FR: Texts = Texts {
    password: "Mot de passe",
    checking: "Vérification…",
    wrong: "Mot de passe incorrect",
    caps_lock: "Verr. Maj activé",
    weekdays: ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août",
        "septembre", "octobre", "novembre", "décembre"],
};
#[rustfmt::skip]
static PL: Texts = Texts {
    password: "Hasło",
    checking: "Sprawdzanie…",
    wrong: "Nieprawidłowe hasło",
    caps_lock: "Caps Lock jest włączony",
    weekdays: ["niedziela", "poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota"],
    months: ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia",
        "września", "października", "listopada", "grudnia"],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_names_select_a_language() {
        assert_eq!(Lang::from_locale("uk_UA.UTF-8"), Some(Lang::Uk));
        assert_eq!(Lang::from_locale("ja"), Some(Lang::Ja));
        assert_eq!(Lang::from_locale("PL-pl"), Some(Lang::Pl));
        assert_eq!(Lang::from_locale("C.UTF-8"), None);
        assert_eq!(Lang::from_locale(""), None);
    }

    #[test]
    fn dates_follow_the_language() {
        let date = |lang: Lang| lang.date(2, 22, 11);
        assert_eq!(date(Lang::En), "Tuesday, December 22");
        assert_eq!(date(Lang::Uk), "вівторок, 22 грудня");
        assert_eq!(date(Lang::Es), "martes, 22 de diciembre");
        assert_eq!(date(Lang::Ja), "12月22日 火曜日");
        assert_eq!(date(Lang::De), "Dienstag, 22. Dezember");
        assert_eq!(date(Lang::Fr), "mardi 22 décembre");
        assert_eq!(date(Lang::Pl), "wtorek, 22 grudnia");
    }
}
