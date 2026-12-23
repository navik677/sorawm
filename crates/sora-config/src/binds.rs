//! Key combinations: names, the shipped table, and changing single ones.

use toml_edit::{DocumentMut, Item, Table, value};

use crate::{Overrides, list, tables};

/// Pseudo keycodes of the scroll wheel, outside the evdev range.
pub const WHEEL_UP: u32 = 0x1_0000;
pub const WHEEL_DOWN: u32 = 0x1_0001;

/// Key names and their evdev codes (input-event-codes.h, not xkb).
pub const KEYS: &[(&str, u32)] = &[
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
    ("0", 11),
    ("escape", 1),
    ("tab", 15),
    ("space", 57),
    ("print", 99),
    ("up", 103),
    ("left", 105),
    ("right", 106),
    ("down", 108),
    ("mute", 113),
    ("volumedown", 114),
    ("volumeup", 115),
    ("playpause", 164),
    ("brightnessdown", 224),
    ("brightnessup", 225),
    ("micmute", 248),
    ("comma", 51),
    ("period", 52),
    ("slash", 53),
    ("semicolon", 39),
    ("minus", 12),
    ("equal", 13),
    ("nexttrack", 163),
    ("prevtrack", 165),
    ("pause", 201),
    ("play", 207),
    ("wheelup", WHEEL_UP),
    ("wheeldown", WHEEL_DOWN),
];

pub fn key_code(name: &str) -> Option<u32> {
    KEYS.iter().find(|(n, _)| *n == name).map(|(_, code)| *code)
}

/// First installed terminal.
const TERMINAL: &str =
    "for t in kitty foot alacritty wezterm xterm; do command -v $t >/dev/null && exec $t; done";

/// Keys, key, action.
const ACTIONS: &[(&str, &str, &str)] = &[
    ("alt", "q", "close"),
    ("alt", "v", "togglefloating"),
    ("alt", "p", "togglepin"),
    ("alt", "f", "togglefullscreen"),
    ("alt", "m", "toggleminimized"),
    ("alt shift", "m", "togglemaximized"),
    ("alt", "r", "layoutnext"),
    ("alt", "n", "focusoutput"),
    ("alt shift", "n", "movetooutput"),
    ("alt shift", "q", "exit"),
    ("ctrl alt", "l", "lock"),
    ("alt", "o", "overview"),
    ("alt", "equal", "zoomin"),
    ("alt", "minus", "zoomout"),
    ("alt", "tab", "switchernext"),
    ("alt shift", "tab", "switcherprev"),
    ("alt", "h", "focusprev"),
    ("alt", "j", "focusprev"),
    ("alt", "k", "focusnext"),
    ("alt", "l", "focusnext"),
    ("alt shift", "h", "swapprev"),
    ("alt shift", "j", "swapprev"),
    ("alt shift", "k", "swapnext"),
    ("alt shift", "l", "swapnext"),
];

/// Keys, key, what it does, command.
const COMMANDS: &[(&str, &str, &str, &str)] = &[
    ("alt", "enter", "Terminal", TERMINAL),
    (
        "alt",
        "d",
        "Launcher",
        "sora-shell toggle launcher || { command -v fuzzel >/dev/null && exec fuzzel; command -v wofi >/dev/null && exec wofi --show drun; exec rofi -show drun; }",
    ),
    ("alt", "a", "Left panel", "sora-shell toggle dashboard"),
    ("alt", "s", "Right panel", "sora-shell toggle sidebar"),
    ("alt", "t", "Top panel", "sora-shell toggle top"),
    ("alt", "b", "Hide or show the bar", "sora-shell bar"),
    ("alt", "c", "Clipboard", "sora-shell toggle clipboard"),
    ("alt", "period", "Emoji", "sora-shell toggle emoji"),
    ("alt", "slash", "All keys", "sora-shell toggle keys"),
    ("alt", "i", "Chat with a model", "sora-shell toggle chat"),
    ("alt", "u", "To do, notes, timer", "sora-shell toggle desk"),
    ("alt", "comma", "Settings", "sora-shell toggle settings"),
    ("alt", "escape", "Session menu", "sora-shell toggle session"),
    ("alt", "w", "Choose a wallpaper", "sora-wallpaper pick"),
    (
        "alt shift",
        "w",
        "Random wallpaper",
        "sora-wallpaper random",
    ),
    (
        "",
        "print",
        "Screenshot of a part",
        "sora-shell snip || { mkdir -p ~/Pictures && grim ~/Pictures/sora-$(date +%Y%m%d-%H%M%S).png; }",
    ),
    (
        "alt",
        "print",
        "Screenshot of the window",
        "sora-shell snip window",
    ),
    (
        "shift",
        "print",
        "Screenshot of the screen",
        "sora-shell snip screen",
    ),
    ("alt shift", "c", "Pick a colour", "sora-shell snip colour"),
];

/// Like `COMMANDS`; they also work on the lock screen. True: repeats while held.
const MEDIA: &[(&str, &str, &str, bool)] = &[
    (
        "volumeup",
        "Louder",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+",
        true,
    ),
    (
        "volumedown",
        "Quieter",
        "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-",
        true,
    ),
    (
        "mute",
        "Sound off or on",
        "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
        false,
    ),
    (
        "micmute",
        "Microphone off or on",
        "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
        false,
    ),
    ("brightnessup", "Brighter", "brightnessctl set 5%+", true),
    // Never quite dark.
    ("brightnessdown", "Darker", "brightnessctl -n set 5%-", true),
    ("playpause", "Play or pause", "playerctl play-pause", false),
    ("play", "Play or pause", "playerctl play-pause", false),
    ("pause", "Pause", "playerctl pause", false),
    ("nexttrack", "Next track", "playerctl next", false),
    ("prevtrack", "Previous track", "playerctl previous", false),
];

/// The binds of a config without any `[[bind]]`.
///
/// The primary modifier is Alt, not Super: while sora runs nested inside
/// another Wayland compositor (the development setup), Super belongs to the
/// parent and never reaches sora. On a standalone session, remap via
/// `[[bind]]` entries in the config.
pub fn defaults() -> Vec<Table> {
    fn bind(keys: &str, key: &str, action: &str) -> Table {
        let mut table = Table::new();
        table.insert("keys", value(keys));
        table.insert("key", value(key));
        table.insert("action", value(action));
        table
    }
    fn spawn(keys: &str, key: &str, does: &str, command: &str) -> Table {
        let mut table = bind(keys, key, "spawn");
        table.insert("command", value(command));
        table.insert("does", value(does));
        table
    }
    let mut binds = Vec::new();
    binds.extend(
        ACTIONS
            .iter()
            .map(|(keys, key, action)| bind(keys, key, action)),
    );
    binds.extend(
        COMMANDS
            .iter()
            .map(|(keys, key, does, command)| spawn(keys, key, does, command)),
    );
    for (key, does, command, repeat) in MEDIA {
        let mut table = spawn("", key, does, command);
        table.insert("locked", value(true));
        if *repeat {
            table.insert("repeat", value(true));
        }
        binds.push(table);
    }
    for index in 0..9 {
        for (keys, action) in [("alt", "workspace"), ("alt shift", "movetoworkspace")] {
            let mut table = bind(keys, &(index + 1).to_string(), action);
            table.insert("arg", value(index));
            binds.push(table);
        }
    }
    binds
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    table.get(key).and_then(Item::as_str).unwrap_or_default()
}

/// The modifiers of a bind; without `keys` it is alt.
pub fn modifiers(table: &Table) -> &str {
    table.get("keys").and_then(Item::as_str).unwrap_or("alt")
}

/// The same for all spellings: `super+ctrl+alt+shift+KEY`.
fn normal(keys: &str, key: &str) -> String {
    let words: Vec<&str> = keys
        .split_whitespace()
        .map(|word| if word == "control" { "ctrl" } else { word })
        .collect();
    let mut combo: Vec<&str> = ["super", "ctrl", "alt", "shift"]
        .into_iter()
        .filter(|name| words.contains(name))
        .collect();
    combo.push(key);
    combo.join("+")
}

pub fn combination(table: &Table) -> String {
    normal(modifiers(table), text(table, "key"))
}

/// Reads `super+shift+q`.
fn parse(combo: &str) -> Result<String, String> {
    let lower = combo.trim().to_lowercase();
    let (keys, key) = lower.rsplit_once('+').unwrap_or(("", &lower));
    if key_code(key).is_none() {
        return Err(format!("{combo}: unknown key {key:?}"));
    }
    let keys = keys.replace('+', " ");
    if let Some(word) = keys
        .split_whitespace()
        .find(|word| !["super", "ctrl", "control", "alt", "shift"].contains(word))
    {
        return Err(format!("{combo}: unknown modifier {word:?}"));
    }
    Ok(normal(&keys, key))
}

/// The binds of `doc`, or the shipped ones.
pub fn of(doc: &DocumentMut) -> Vec<Table> {
    match doc.get("bind") {
        Some(Item::ArrayOfTables(binds)) => binds.iter().cloned().collect(),
        _ => defaults(),
    }
}

/// A bind in the overrides takes the place of the ones with the same
/// combination; the action `none` only removes them.
pub(crate) fn merge(base: &mut DocumentMut, over: &Item) {
    let mut binds = of(base);
    for new in tables(Some(over)) {
        let combo = combination(&new);
        binds.retain(|old| combination(old) != combo);
        if text(&new, "action") != "none" {
            binds.push(new);
        }
    }
    base.insert("bind", list(binds));
}

/// Moves what `old` does to `new`. `base` is the config without overrides.
pub fn change(
    base: &DocumentMut,
    overrides: &mut Overrides,
    old: &str,
    new: &str,
) -> Result<(), String> {
    let (old, new) = (parse(old)?, parse(new)?);
    if old == new {
        return Ok(());
    }
    let mut merged = base.clone();
    crate::merge(&mut merged, &overrides.doc);
    let binds = of(&merged);
    let find = |combo: &str| binds.iter().find(|bind| combination(bind) == combo);
    let Some(moved) = find(&old) else {
        return Err(format!("{old} does nothing"));
    };
    if let Some(taken) = find(&new) {
        return Err(format!("{new} is taken: {}", describe(taken)));
    }

    let base = of(base);
    let mut own = tables(overrides.doc.get("bind"));
    own.retain(|bind| ![&old, &new].contains(&&combination(bind)));
    if base.iter().any(|bind| combination(bind) == old) {
        let mut none = named(&old);
        none.insert("action", value("none"));
        own.push(none);
    }
    let mut moved = moved.clone();
    let target = named(&new);
    for (key, item) in target.iter() {
        moved.insert(key, item.clone());
    }
    // Back where config.toml has it: nothing to override any more.
    let same = |bind: &Table| {
        combination(bind) == new
            && ["action", "command"]
                .iter()
                .all(|key| text(bind, key) == text(&moved, key))
            && ["arg", "x", "y"].iter().all(|key| {
                let number = |table: &Table| table.get(key).and_then(Item::as_integer);
                number(bind) == number(&moved)
            })
    };
    if !base.iter().any(same) {
        // Comments above the bind in config.toml belong there.
        moved.decor_mut().clear();
        let mut clean = Table::new();
        for (key, item) in moved.iter() {
            if let Some(item) = item.as_value() {
                clean.insert(key, value(item.clone().decorated(" ", "")));
            }
        }
        own.push(clean);
    }
    if own.is_empty() {
        overrides.doc.remove("bind");
    } else {
        overrides.doc.insert("bind", list(own));
    }
    Ok(())
}

fn named(combo: &str) -> Table {
    let (keys, key) = combo.rsplit_once('+').unwrap_or(("", combo));
    let mut table = Table::new();
    table.insert("keys", value(keys.replace('+', " ")));
    table.insert("key", value(key));
    table
}

/// What a bind does, in a few words: its own (`does`), or made from the action.
pub fn describe(bind: &Table) -> String {
    let does = text(bind, "does");
    if !does.is_empty() {
        return does.to_string();
    }
    match (text(bind, "action"), text(bind, "command")) {
        ("spawn", command) => command.to_string(),
        (action, _) => match bind.get("arg").and_then(Item::as_integer) {
            Some(arg) => format!("{action} {arg}"),
            None => action.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "# keys\n[[bind]]\nkeys = \"super\"\nkey = \"q\"\naction = \"close\"\n\
        # terminal\n[[bind]]\nkeys = \"shift super\"\nkey = \"enter\"\naction = \"spawn\"\n\
        command = \"foot\"\nrepeat = true # often\n";

    fn change_all(base: &DocumentMut, steps: &[(&str, &str)]) -> Overrides {
        let mut over = Overrides::open(std::path::Path::new("/nonexistent")).unwrap();
        for (old, new) in steps {
            change(base, &mut over, old, new).unwrap();
        }
        over
    }

    fn all(base: &DocumentMut, over: &Overrides) -> Vec<(String, String)> {
        let mut doc = base.clone();
        crate::merge(&mut doc, &over.doc);
        // As a program would read it.
        let doc = doc.to_string().parse().unwrap();
        of(&doc)
            .iter()
            .map(|b| (combination(b), describe(b)))
            .collect()
    }

    #[test]
    fn a_bind_moves_with_everything_it_has() {
        let base = CONFIG.parse().unwrap();
        let over = change_all(&base, &[("Super+Shift+Enter", "super+t")]);
        let binds = all(&base, &over);
        assert_eq!(
            binds,
            [
                ("super+q".to_string(), "close".to_string()),
                ("super+t".to_string(), "foot".to_string())
            ]
        );
        assert!(over.doc.to_string().contains("repeat = true"));
        // Twice, and back again: nothing is left behind.
        let over = change_all(&base, &[("super+q", "super+w"), ("super+w", "super+e")]);
        assert_eq!(tables(over.doc.get("bind")).len(), 2);
        let over = change_all(&base, &[("super+q", "super+w"), ("super+w", "super+q")]);
        assert!(over.doc.is_empty(), "{}", over.doc);
    }

    #[test]
    fn the_shipped_config_has_the_default_binds() {
        let shipped: DocumentMut = include_str!("../../../examples/config.gruvbox.toml")
            .parse()
            .unwrap();
        let sorted = |binds: Vec<Table>| {
            let mut all: Vec<_> = (binds.iter())
                .map(|bind| {
                    let mut fields: Vec<_> = (bind.iter())
                        .map(|(key, item)| format!("{key}={}", item.to_string().trim()))
                        .collect();
                    fields.sort();
                    (combination(bind), fields)
                })
                .collect();
            all.sort();
            all
        };
        let defaults = sorted(defaults());
        assert!(defaults.windows(2).all(|pair| pair[0].0 != pair[1].0));
        // Five workspaces there.
        let few: Vec<_> = (defaults.into_iter())
            .filter(|(combo, _)| !combo.ends_with(['6', '7', '8', '9']))
            .collect();
        assert_eq!(sorted(of(&shipped)), few);
    }

    #[test]
    fn taken_and_unknown_combinations_are_refused() {
        let base = CONFIG.parse().unwrap();
        let mut over = change_all(&base, &[]);
        let mut fails = |old, new| change(&base, &mut over, old, new).unwrap_err();
        assert!(fails("super+q", "super+shift+enter").contains("foot"));
        assert!(fails("super+x", "super+y").contains("nothing"));
        assert!(fails("super+q", "super+nokey").contains("nokey"));
        assert!(fails("super+q", "hyper+w").contains("hyper"));
        assert!(over.doc.is_empty());
    }

    #[test]
    fn shipped_binds_can_be_changed_too() {
        let base = DocumentMut::new();
        let over = change_all(&base, &[("alt+q", "alt+x")]);
        let binds = all(&base, &over);
        assert_eq!(binds.len(), defaults().len());
        assert!(binds.contains(&("alt+x".to_string(), "close".to_string())));
        assert!(!binds.iter().any(|(combo, _)| combo == "alt+q"));
    }

    #[test]
    fn shipped_binds_have_known_keys() {
        assert!(
            defaults()
                .iter()
                .all(|bind| key_code(text(bind, "key")).is_some())
        );
    }
}
