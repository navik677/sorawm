//! Tells other programs whether it is light or dark. GTK reads this setting
//! itself; Qt, browsers and Flatpaks get it from xdg-desktop-portal-gtk.

use std::{
    env,
    path::PathBuf,
    process::{Command, Stdio},
};

use sora_config::Scheme;

const INTERFACE: &str = "org.gnome.desktop.interface";

pub fn announce(scheme: Scheme) {
    set("color-scheme", &format!("prefer-{}", scheme.name()));
    // GTK 3 does not know the setting above, only two themes.
    if let Some(theme) = get("gtk-theme")
        && let Some(other) = counterpart(&theme, scheme, installed)
    {
        set("gtk-theme", &other);
    }
}

/// `Name` for light and `Name-dark` for dark, when there is such a theme.
fn counterpart(theme: &str, scheme: Scheme, exists: impl Fn(&str) -> bool) -> Option<String> {
    let light = theme
        .strip_suffix("-dark")
        .or_else(|| theme.strip_suffix("-Dark"));
    let names = match (scheme, light) {
        (Scheme::Light, Some(light)) => vec![light.to_string()],
        (Scheme::Dark, None) => vec![format!("{theme}-dark"), format!("{theme}-Dark")],
        _ => Vec::new(),
    };
    names.into_iter().find(|name| exists(name))
}

fn installed(theme: &str) -> bool {
    // Part of GTK itself.
    if ["Adwaita", "Adwaita-dark"].contains(&theme) {
        return true;
    }
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data = env::var("XDG_DATA_DIRS").unwrap_or_default();
    let shared = data.split(':').chain(["/usr/local/share", "/usr/share"]);
    [home.join(".themes"), home.join(".local/share/themes")]
        .into_iter()
        .chain(shared.map(|dir| PathBuf::from(dir).join("themes")))
        .any(|dir| dir.is_absolute() && dir.join(theme).is_dir())
}

fn get(key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", INTERFACE, key])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    Some(text.trim().trim_matches('\'').to_string()).filter(|text| !text.is_empty())
}

/// Not every system has the schema; then there is nobody to tell.
fn set(key: &str, value: &str) {
    if get(key).is_none_or(|old| old == value) {
        return;
    }
    let status = Command::new("gsettings")
        .args(["set", INTERFACE, key, value])
        .status();
    if !status.is_ok_and(|status| status.success()) {
        eprintln!("sora-wallpaper: gsettings could not set {key}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk_themes_change_to_their_counterpart() {
        let there = |name: &str| ["adw-gtk3", "adw-gtk3-dark", "Breeze-Dark"].contains(&name);
        let to = |theme, scheme| counterpart(theme, scheme, there);
        assert_eq!(
            to("adw-gtk3-dark", Scheme::Light).as_deref(),
            Some("adw-gtk3")
        );
        assert_eq!(
            to("adw-gtk3", Scheme::Dark).as_deref(),
            Some("adw-gtk3-dark")
        );
        assert_eq!(to("Breeze", Scheme::Dark).as_deref(), Some("Breeze-Dark"));
        assert_eq!(to("adw-gtk3", Scheme::Light), None);
        assert_eq!(to("Lonely", Scheme::Dark), None);
        assert_eq!(to("Lonely-dark", Scheme::Light), None);
    }
}
