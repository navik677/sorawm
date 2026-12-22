//! User configuration (TOML) and its defaults.
//!
//! Example `~/.config/sora/config.toml`:
//!
//! ```toml
//! [general]
//! workspaces = 4
//! gap = 6
//!
//! [[bind]]
//! keys = "alt"
//! key = "q"
//! action = "close"
//!
//! [[bind]]
//! keys = "alt shift"
//! key = "1"
//! action = "movetoworkspace"
//! arg = 1
//! ```

use std::path::Path;

/// Key modifiers recognized in `keys`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Super,
    Shift,
    Ctrl,
    Alt,
}

pub const MOD_SUPER: u8 = 1 << 0;
pub const MOD_SHIFT: u8 = 1 << 1;
pub const MOD_CTRL: u8 = 1 << 2;
pub const MOD_ALT: u8 = 1 << 3;

impl Modifier {
    /// Bitmask used to compare against the currently held modifiers.
    pub fn mask(self) -> u8 {
        match self {
            Modifier::Super => MOD_SUPER,
            Modifier::Shift => MOD_SHIFT,
            Modifier::Ctrl => MOD_CTRL,
            Modifier::Alt => MOD_ALT,
        }
    }
}

/// Bitmask of a modifier list.
pub fn mods_mask(mods: &[Modifier]) -> u8 {
    mods.iter().fold(0, |acc, m| acc | m.mask())
}

/// Actions a bind can trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Close,
    Workspace(usize),
    MoveToWorkspace(usize),
    FocusNext,
    FocusPrev,
    ToggleFloating,
    ToggleMaximized,
    ToggleFullscreen,
    ToggleMinimized,
    SwapNext,
    SwapPrev,
    /// Spawn a shell command (config field `command`) as a detached child
    /// pointed at sora's Wayland socket.
    Spawn(String),
    Exit,
}

/// A single key binding.
#[derive(Debug, Clone)]
pub struct Bind {
    pub mods: Vec<Modifier>,
    pub key: u32,
    pub action: Action,
}

/// Input device settings.
#[derive(Debug, Clone, Default)]
pub struct InputConfig {
    pub natural_scroll: bool,
}

/// Parsed configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub workspaces: usize,
    /// Gap between tiled windows (and around the tiling zone), in logical
    /// pixels; each window is inset by `gap / 2` on every side. 0 = none.
    pub gap: i32,
    pub input: InputConfig,
    /// Commands executed once at compositor startup.
    pub autostart: Vec<String>,
    pub binds: Vec<Bind>,
}

/// Last-modified time of a file, for the config watcher fallback.
pub fn mtime_of(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

// Linux input keycodes (input-event-codes.h, i.e. evdev — NOT xkb) for
// the keys we map by name. main.rs converts the incoming xkb keycodes
// (evdev + 8) back to evdev before matching.
const KEY_MAP: &[(&str, u32)] = &[
    ("q", 16),
    ("enter", 28),
    ("w", 17),
    ("e", 18),
    ("r", 19),
    ("t", 20),
    ("y", 21),
    ("u", 22),
    ("i", 23),
    ("o", 24),
    ("p", 25),
    ("a", 30),
    ("s", 31),
    ("d", 32),
    ("f", 33),
    ("g", 34),
    ("h", 35),
    ("j", 36),
    ("k", 37),
    ("l", 38),
    ("z", 44),
    ("x", 45),
    ("c", 46),
    ("v", 47),
    ("b", 48),
    ("n", 49),
    ("m", 50),
    ("1", 2),
    ("2", 3),
    ("3", 4),
    ("4", 5),
    ("5", 6),
    ("6", 7),
    ("7", 8),
    ("8", 9),
    ("9", 10),
];

fn key_code(name: &str) -> Option<u32> {
    KEY_MAP
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, code)| *code)
}

fn modifier(name: &str) -> Option<Modifier> {
    match name {
        "super" => Some(Modifier::Super),
        "shift" => Some(Modifier::Shift),
        "ctrl" | "control" => Some(Modifier::Ctrl),
        "alt" => Some(Modifier::Alt),
        _ => None,
    }
}

/// The binding table shipped when the user config is absent or incomplete.
///
/// The primary modifier is Alt, not Super: while sora runs nested inside
/// another Wayland compositor (the development setup), Super belongs to the
/// parent and never reaches sora. On a standalone session, remap via
/// `[[bind]]` entries in the config.
pub fn default_binds() -> Vec<Bind> {
    let mut binds = Vec::new();
    let mut push = |keys: &str, key: &str, action: Action| {
        let mods = keys
            .split_whitespace()
            .filter_map(modifier)
            .collect::<Vec<_>>();
        if let Some(code) = key_code(key) {
            binds.push(Bind {
                mods,
                key: code,
                action,
            });
        }
    };
    push("alt", "q", Action::Close);
    push("alt", "v", Action::ToggleFloating);
    push("alt", "f", Action::ToggleFullscreen);
    push("alt", "m", Action::ToggleMinimized);
    push("alt shift", "m", Action::ToggleMaximized);
    push("alt shift", "q", Action::Exit);
    push("alt", "enter", Action::Spawn("kitty".to_string()));
    for (index, digit) in ["1", "2", "3", "4", "5", "6", "7", "8", "9"]
        .into_iter()
        .enumerate()
    {
        push("alt", digit, Action::Workspace(index));
        push("alt shift", digit, Action::MoveToWorkspace(index));
    }
    push("alt", "h", Action::FocusPrev);
    push("alt", "j", Action::FocusPrev);
    push("alt", "k", Action::FocusNext);
    push("alt", "l", Action::FocusNext);
    push("alt shift", "h", Action::SwapPrev);
    push("alt shift", "j", Action::SwapPrev);
    push("alt shift", "k", Action::SwapNext);
    push("alt shift", "l", Action::SwapNext);
    binds
}

/// Defaults with no binds overridden.
pub fn default_config() -> Config {
    Config {
        workspaces: 4,
        gap: 0,
        input: InputConfig::default(),
        autostart: Vec::new(),
        binds: default_binds(),
    }
}

/// Parses a TOML config file. Unknown keys are ignored, unknown binds are
/// dropped with a warning so a typo cannot brick the keymap.
pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|err| format!("parse error: {err}"))?;

    let mut config = default_config();

    if let Some(general) = doc.get("general").and_then(|g| g.as_table()) {
        if let Some(workspaces) = general.get("workspaces").and_then(|w| w.as_integer())
            && workspaces > 0
        {
            config.workspaces = workspaces as usize;
        }
        if let Some(gap) = general.get("gap").and_then(|g| g.as_integer()) {
            config.gap = gap.max(0) as i32;
        }
    }

    if let Some(input) = doc.get("input").and_then(|i| i.as_table())
        && let Some(natural) = input.get("natural_scroll").and_then(|v| v.as_bool())
    {
        config.input.natural_scroll = natural;
    }

    if let Some(autostart) = doc.get("autostart").and_then(|a| a.as_table())
        && let Some(commands) = autostart.get("exec-once").and_then(|v| v.as_array())
    {
        for command in commands.iter().filter_map(|v| v.as_str()) {
            if !command.trim().is_empty() {
                config.autostart.push(command.to_string());
            }
        }
    }

    if let Some(items) = doc.get("bind").and_then(|b| b.as_array_of_tables()) {
        let mut binds = Vec::new();
        for table in items.iter() {
            let keys = table.get("keys").and_then(|k| k.as_str()).unwrap_or("alt");
            let key_name = table.get("key").and_then(|k| k.as_str()).unwrap_or("");
            let action = table.get("action").and_then(|a| a.as_str()).unwrap_or("");
            let arg = table.get("arg").and_then(|a| a.as_integer()).unwrap_or(0);
            let command = table
                .get("command")
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string();

            let mut mods: Vec<Modifier> = Vec::new();
            let mut unknown_modifier = false;
            for token in keys.split_whitespace() {
                match modifier(token) {
                    Some(m) => mods.push(m),
                    None => {
                        tracing::warn!(modifier = token, "config: unknown modifier");
                        unknown_modifier = true;
                    }
                }
            }
            if unknown_modifier {
                // Dropping the whole bind avoids turning a typo into an
                // unintended bare-key binding.
                continue;
            }
            let Some(code) = key_code(key_name) else {
                tracing::warn!(key = key_name, "config: unknown key name");
                continue;
            };
            let action = match action {
                "close" => Action::Close,
                "togglefloating" => Action::ToggleFloating,
                "togglemaximized" => Action::ToggleMaximized,
                "togglefullscreen" => Action::ToggleFullscreen,
                "toggleminimized" => Action::ToggleMinimized,
                "swapnext" => Action::SwapNext,
                "swapprev" => Action::SwapPrev,
                "spawn" => {
                    if command.is_empty() {
                        tracing::warn!("config: spawn bind without command");
                        continue;
                    }
                    Action::Spawn(command)
                }
                "exit" => Action::Exit,
                "focusnext" => Action::FocusNext,
                "focusprev" => Action::FocusPrev,
                "workspace" => Action::Workspace(arg.max(0) as usize),
                "movetoworkspace" => Action::MoveToWorkspace(arg.max(0) as usize),
                _ => {
                    tracing::warn!(action, "config: unknown action");
                    continue;
                }
            };
            binds.push(Bind {
                mods,
                key: code,
                action,
            });
        }
        config.binds = binds;
    }

    Ok(config)
}

/// Loads the config from `path`, falling back to defaults when missing.
pub fn load_or_default(path: &Path) -> Config {
    match load(path) {
        Ok(config) => config,
        Err(err) => {
            tracing::warn!(error = %err, "config: load failed, using defaults");
            default_config()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_the_classic_keymap() {
        let config = default_config();
        assert_eq!(config.workspaces, 4);
        // alt+q closes, alt+v toggles floating, alt+shift+q exits.
        assert!(config.binds.iter().any(|b| b.key == key_code("q").unwrap()
            && b.mods == [Modifier::Alt]
            && b.action == Action::Close));
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.key == key_code("v").unwrap() && b.action == Action::ToggleFloating)
        );
        assert!(config.binds.iter().any(|b| b.key == key_code("q").unwrap()
            && b.mods == [Modifier::Alt, Modifier::Shift]
            && b.action == Action::Exit));
        // Window-state toggles: alt+f fullscreen, alt+m minimize,
        // alt+shift+m maximize.
        assert!(config.binds.iter().any(|b| b.key == key_code("f").unwrap()
            && b.mods == [Modifier::Alt]
            && b.action == Action::ToggleFullscreen));
        assert!(config.binds.iter().any(|b| b.key == key_code("m").unwrap()
            && b.mods == [Modifier::Alt]
            && b.action == Action::ToggleMinimized));
        assert!(config.binds.iter().any(|b| b.key == key_code("m").unwrap()
            && b.mods == [Modifier::Alt, Modifier::Shift]
            && b.action == Action::ToggleMaximized));
        // Window swaps: alt+shift+h/j previous, alt+shift+k/l next.
        assert!(config.binds.iter().any(|b| b.key == key_code("l").unwrap()
            && b.mods == [Modifier::Alt, Modifier::Shift]
            && b.action == Action::SwapNext));
        assert!(config.binds.iter().any(|b| b.key == key_code("h").unwrap()
            && b.mods == [Modifier::Alt, Modifier::Shift]
            && b.action == Action::SwapPrev));
        // Terminal: alt+enter spawns kitty.
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.key == key_code("enter").unwrap()
                    && b.mods == [Modifier::Alt]
                    && matches!(&b.action, Action::Spawn(cmd) if cmd == "kitty"))
        );
    }

    #[test]
    fn parses_gap_setting() {
        let toml = r#"
            [general]
            gap = 6
        "#;
        let path = std::env::temp_dir().join("sora-config-gap-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.gap, 6);
        // Negative gaps clamp to 0; absent key keeps the default.
        assert_eq!(default_config().gap, 0);
    }

    #[test]
    fn parses_window_state_actions() {
        let toml = r#"
            [[bind]]
            keys = "super"
            key = "f"
            action = "togglefullscreen"

            [[bind]]
            keys = "super"
            key = "m"
            action = "toggleminimized"

            [[bind]]
            keys = "super shift"
            key = "m"
            action = "togglemaximized"
        "#;
        let path = std::env::temp_dir().join("sora-config-state-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.binds.len(), 3);
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.action == Action::ToggleFullscreen)
        );
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.action == Action::ToggleMinimized)
        );
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.action == Action::ToggleMaximized)
        );
    }

    #[test]
    fn drops_binds_with_unknown_modifiers() {
        let toml = r#"
            [[bind]]
            keys = "supper"
            key = "q"
            action = "close"

            [[bind]]
            keys = "alt"
            key = "q"
            action = "close"
        "#;
        let path = std::env::temp_dir().join("sora-config-modifier-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.binds.len(), 1);
        assert_eq!(config.binds[0].mods, [Modifier::Alt]);
    }

    #[test]
    fn parses_custom_binds_and_workspaces() {
        let toml = r#"
            [general]
            workspaces = 6

            [[bind]]
            keys = "super ctrl"
            key = "space" # unknown key name: dropped

            [[bind]]
            keys = "super"
            key = "d"
            action = "focusnext"

            [[bind]]
            keys = "super shift"
            key = "2"
            action = "movetoworkspace"
            arg = 1
        "#;
        let path = std::env::temp_dir().join("sora-config-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.workspaces, 6);
        // Unknown key name is dropped, so exactly two binds survive.
        assert_eq!(config.binds.len(), 2);
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.action == Action::FocusNext && b.mods == [Modifier::Super])
        );
        assert!(
            config
                .binds
                .iter()
                .any(|b| b.action == Action::MoveToWorkspace(1)
                    && b.mods == [Modifier::Super, Modifier::Shift])
        );
    }
}
