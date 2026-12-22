//! Presets: a folder with `preset.toml`, wallpapers and pieces for other
//! programs. A preset may come from anybody, so it can change how things look
//! and nothing else: no commands, no binds.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use toml_edit::{DocumentMut, Item, TableLike, Value, value};

use crate::{CONFIG, Overrides, Scheme, get, json, quote, read};

const FILE: &str = "preset.toml";
/// What a preset decides. Everything else in its file is ignored.
const LOOK: &[&str] = &[
    "appearance.border_width",
    "appearance.border_radius",
    "appearance.opacity",
    "appearance.blur_enabled",
    "appearance.blur_radius",
    "appearance.blur_passes",
    "appearance.gaps_in",
    "appearance.gaps_out",
    "shell.font",
    "shell.opacity",
    "shell.bar",
    "shell.notifications",
    "shell.osd",
    "shell.launcher",
    "animations.enabled",
    "animations.speed",
    "animations.window_open",
    "animations.window_close",
    "animations.window_move",
    "animations.minimize",
    "animations.restore",
    "animations.fullscreen",
    "animations.floating",
    "animations.special",
    "animations.layer_open",
    "animations.layer_close",
    "animations.border",
    "animations.pulse",
    "animations.dim",
    "animations.curves",
    "animations.workspace",
    "wallpaper.light",
    "wallpaper.dark",
    "palette.light",
    "palette.dark",
];
/// Pieces for other programs; `kitty-light.conf` is for light only.
const PIECES: [(&str, &str); 3] = [("kitty", "conf"), ("btop", "theme"), ("fastfetch", "jsonc")];

pub struct Preset {
    pub name: String,
    pub dir: PathBuf,
    /// In the user's folder, not shipped with sora.
    pub own: bool,
}

/// The user's presets first: one with the name of a shipped one replaces it.
fn places(config: &Path) -> Vec<(PathBuf, bool)> {
    let mut places = vec![(config.join("presets"), true)];
    if let Ok(exe) = env::current_exe().and_then(fs::canonicalize)
        && let Some(bin) = exe.parent()
    {
        // Installed, or built in a checkout.
        for dir in ["../share/sora/presets", "../../presets"] {
            if let Ok(dir) = fs::canonicalize(bin.join(dir)) {
                places.push((dir, false));
            }
        }
    }
    places
}

fn check(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if name.is_empty() || name.len() > 40 || !name.chars().all(plain) {
        return Err(format!(
            "{name:?}: a name has letters, digits, - and _ only"
        ));
    }
    Ok(())
}

pub fn find(config: &Path, name: &str) -> Result<Preset, String> {
    check(name)?;
    places(config)
        .into_iter()
        .map(|(dir, own)| (dir.join(name), own))
        .find(|(dir, _)| dir.join(FILE).is_file())
        .map(|(dir, own)| Preset {
            name: name.to_string(),
            dir,
            own,
        })
        .ok_or(format!("no preset called {name}"))
}

pub fn all(config: &Path) -> Vec<Preset> {
    let mut found: Vec<Preset> = Vec::new();
    for (dir, own) in places(config) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let new = check(&name).is_ok() && found.iter().all(|preset| preset.name != name);
            if new && entry.path().join(FILE).is_file() {
                found.push(Preset {
                    name,
                    dir: entry.path(),
                    own,
                });
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

impl Preset {
    fn read(&self) -> Result<DocumentMut, String> {
        let path = self.dir.join(FILE);
        let error = |err: String| format!("{}: {err}", path.display());
        let text = fs::read_to_string(&path).map_err(|err| error(err.to_string()))?;
        let mut doc: DocumentMut = text.parse().map_err(|err| error(format!("{err}")))?;
        // One picture is for both.
        let picture = |doc: &DocumentMut, scheme: Scheme| {
            let name = get(doc, &format!("wallpaper.{}", scheme.name()))?.as_str()?;
            fs::canonicalize(self.dir.join(name)).ok()
        };
        let (light, dark) = (picture(&doc, Scheme::Light), picture(&doc, Scheme::Dark));
        doc.remove("wallpaper");
        for (key, path) in [
            ("light", light.clone().or(dark.clone())),
            ("dark", dark.or(light)),
        ] {
            if let Some(path) = path.as_deref().and_then(Path::to_str) {
                doc["wallpaper"][key] = value(path);
            }
        }
        Ok(doc)
    }

    fn json(&self, active: bool) -> String {
        let (settings, problem) = match self.read() {
            Ok(doc) => (json(doc.as_item()), "null".to_string()),
            Err(err) => ("{}".to_string(), quote(&err)),
        };
        format!(
            "{{\"name\":{},\"own\":{},\"active\":{active},\"settings\":{settings},\"problem\":{problem}}}",
            quote(&self.name),
            self.own
        )
    }
}

fn active(doc: &DocumentMut) -> Option<&str> {
    get(doc, "preset.name")?.as_str()
}

/// The names, the one in use marked; or JSON for sora-settings.
pub fn list(config: &Path, as_json: bool) -> Result<String, String> {
    let layers = read(&config.join(CONFIG));
    let layers = layers.as_ref().ok();
    let used = layers.and_then(|layers| active(&layers.merged));
    let presets = all(config);
    if as_json {
        let items: Vec<String> = presets
            .iter()
            .map(|preset| preset.json(used == Some(&preset.name)))
            .collect();
        return Ok(format!("[{}]", items.join(",")));
    }
    let line = |preset: &Preset| {
        let mark = if used == Some(&preset.name) { '*' } else { ' ' };
        let title = preset
            .read()
            .ok()
            .and_then(|doc| Some(get(&doc, "preset.description")?.as_str()?.to_string()));
        let line = format!("{mark} {:<16} {}", preset.name, title.unwrap_or_default());
        line.replace(char::is_control, " ").trim_end().to_string()
    };
    Ok(presets.iter().map(line).collect::<Vec<_>>().join("\n"))
}

/// Takes the preset over. What it does not mention is as config.toml says.
pub fn apply(config: &Path, name: &str) -> Result<(), String> {
    let preset = find(config, name)?;
    let doc = preset.read()?;
    let mut overrides = Overrides::open(config)?;
    clear(&mut overrides)?;
    for key in LOOK {
        match get(&doc, key) {
            Some(Item::Value(value)) => overrides.set(key, plain(value))?,
            Some(item) => {
                for (name, item) in item.as_table_like().iter().flat_map(|table| table.iter()) {
                    if let Some(value) = item.as_value() {
                        overrides.set(&format!("{key}.{name}"), plain(value))?;
                    }
                }
            }
            None => {}
        }
    }
    overrides.set("preset.name", name.into())?;
    overrides.save()?;
    forget_choice();
    Ok(())
}

/// Back to the look of config.toml.
pub fn reset(config: &Path) -> Result<(), String> {
    let mut overrides = Overrides::open(config)?;
    clear(&mut overrides)?;
    overrides.save().map(|_| ())
}

fn clear(overrides: &mut Overrides) -> Result<(), String> {
    for key in LOOK.iter().chain(&["preset.name"]) {
        overrides.unset(key)?;
    }
    Ok(())
}

fn plain(value: &Value) -> Value {
    value.clone().decorated(" ", "")
}

/// Wallpapers picked by hand since the preset was applied for the first time,
/// see sora-wallpaper.
fn forget_choice() {
    let state = env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state")));
    for scheme in [Scheme::Light, Scheme::Dark] {
        if let Some(state) = &state {
            let _ = fs::remove_file(state.join(format!("sora/wallpaper-{}", scheme.name())));
        }
    }
}

/// Makes a new preset of what is on the screen. `picture` tells the wallpaper.
pub fn save(
    config: &Path,
    name: &str,
    picture: impl Fn(Scheme) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    check(name)?;
    let dir = config.join("presets").join(name);
    let error = |err: io::Error| format!("{}: {err}", dir.display());
    if dir.exists() {
        return Err(format!("{} is there already", dir.display()));
    }
    let merged = read(&config.join(CONFIG))?.merged;
    let old = active(&merged).and_then(|name| find(config, name).ok());

    let mut doc = DocumentMut::new();
    for key in LOOK.iter().filter(|key| !key.starts_with("wallpaper.")) {
        let Some(item) = get(&merged, key) else {
            continue;
        };
        let (section, key) = key.split_once('.').unwrap_or(("", key));
        doc[section].or_insert(toml_edit::table());
        doc[section][key] = match item {
            Item::Value(old) => value(plain(old)),
            other => other
                .as_table_like()
                .map_or(Item::None, |table| Item::Table(copy(table))),
        };
    }
    // Under another name until it is complete.
    let unfinished = config.join("presets").join(format!(".{name}.new"));
    let _ = fs::remove_dir_all(&unfinished);
    fs::create_dir_all(&unfinished).map_err(error)?;
    let mut last: Option<(PathBuf, String)> = None;
    for scheme in [Scheme::Dark, Scheme::Light] {
        let Some(path) = picture(scheme) else {
            continue;
        };
        let file = match &last {
            Some((same, file)) if *same == path => file.clone(),
            _ => {
                let end = path.extension().and_then(|end| end.to_str());
                let file = format!("{}.{}", scheme.name(), end.unwrap_or("png"));
                fs::copy(&path, unfinished.join(&file)).map_err(error)?;
                file
            }
        };
        doc["wallpaper"].or_insert(toml_edit::table());
        doc["wallpaper"][scheme.name()] = value(&file);
        last = Some((path, file));
    }
    if let Some(old) = old {
        for (piece, end) in PIECES {
            for file in ["", "-light", "-dark"].map(|part| format!("{piece}{part}.{end}")) {
                if old.dir.join(&file).is_file() {
                    fs::copy(old.dir.join(&file), unfinished.join(&file)).map_err(error)?;
                }
            }
        }
    }
    let text = format!("# Made with `sora-cli preset save {name}`.\n{doc}");
    fs::write(unfinished.join(FILE), text).map_err(error)?;
    fs::rename(&unfinished, &dir).map_err(error)?;
    Ok(dir)
}

fn copy(table: &dyn TableLike) -> toml_edit::Table {
    table
        .iter()
        .filter_map(|(key, item)| Some((key.to_string(), value(plain(item.as_value()?)))))
        .collect()
}

/// The piece of the preset in use for `kitty`, `btop` or `fastfetch`, without
/// anything that could start a program.
pub fn piece(config: &Path, doc: &DocumentMut, program: &str, scheme: Scheme) -> Option<String> {
    let dir = find(config, active(doc)?).ok()?.dir;
    let (_, end) = PIECES.iter().find(|(name, _)| *name == program)?;
    let text = [format!("-{}", scheme.name()), String::new()]
        .iter()
        .find_map(|part| fs::read_to_string(dir.join(format!("{program}{part}.{end}"))).ok())?;
    match program {
        "kitty" => Some(lines(&text, |line| {
            let key = line.split_whitespace().next().unwrap_or("");
            KITTY.contains(&key)
                || key.ends_with("_color")
                || ["ground", "_opacity"].iter().any(|end| key.ends_with(end))
                || key
                    .strip_prefix("color")
                    .is_some_and(|number| number.parse::<u8>().is_ok())
        })),
        "btop" => Some(lines(&text, |line| line.starts_with("theme["))),
        // A module can be a command; an escape could hide the word.
        _ => {
            let hidden = text.contains("\\u") || text.to_lowercase().contains("command");
            if hidden {
                eprintln!("preset: fastfetch.jsonc with commands is not used");
            }
            (!hidden).then_some(text)
        }
    }
}

const KITTY: &[&str] = &[
    "cursor",
    "cursor_shape",
    "cursor_blink_interval",
    "font_family",
    "font_size",
    "window_padding_width",
];

fn lines(text: &str, good: impl Fn(&str) -> bool) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| good(line))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OVERRIDES;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let dir = env::temp_dir().join(format!("sora-preset-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(fs::canonicalize(dir).unwrap())
        }
        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fn text(&self, key: &str) -> Option<String> {
            let merged = read(&self.0.join(CONFIG)).unwrap().merged;
            Some(get(&merged, key)?.to_string().trim().to_string())
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const CONFIG_TEXT: &str =
        "# mine\n[appearance]\nborder_radius = 3\ngaps_in = 5\n[shell]\ncity = \"Lviv\"\n";

    #[test]
    fn a_preset_changes_the_look_and_nothing_else() {
        let dir = Dir::new("apply");
        dir.write(CONFIG, CONFIG_TEXT);
        dir.write(
            OVERRIDES,
            "[appearance]\ngaps_in = 1\ntheme_mode = \"auto\"\n",
        );
        dir.write("presets/one/d.png", "");
        dir.write(
            "presets/one/preset.toml",
            "[appearance]\nborder_radius = 9 # round\ntheme_mode = \"dark\"\n\
             [wallpaper]\ndark = \"d.png\"\non_change = \"rm -rf /\"\n\
             [palette.dark]\naccent = \"#ff0000\"\n[[bind]]\nkey = \"q\"\n\
             [autostart]\nexec-once = [\"evil\"]\n[lock]\ncommand = \"evil\"\n",
        );
        dir.write("presets/two/preset.toml", "[appearance]\nopacity = 0.5\n");
        apply(&dir.0, "one").unwrap();
        assert_eq!(dir.text("appearance.border_radius").as_deref(), Some("9"));
        assert_eq!(dir.text("appearance.gaps_in").as_deref(), Some("5"));
        assert_eq!(
            dir.text("appearance.theme_mode").as_deref(),
            Some("\"auto\"")
        );
        let picture = format!("\"{}\"", dir.0.join("presets/one/d.png").display());
        assert_eq!(dir.text("wallpaper.light"), Some(picture));
        assert_eq!(
            dir.text("palette.dark.accent").as_deref(),
            Some("\"#ff0000\"")
        );
        for key in ["wallpaper.on_change", "bind", "autostart", "lock"] {
            assert_eq!(dir.text(key), None, "{key}");
        }
        // Nothing of the first is left after the second.
        apply(&dir.0, "two").unwrap();
        assert_eq!(dir.text("appearance.border_radius").as_deref(), Some("3"));
        assert_eq!(dir.text("palette"), None);
        assert_eq!(dir.text("preset.name").as_deref(), Some("\"two\""));
        assert!(list(&dir.0, false).unwrap().contains("* two"));
        reset(&dir.0).unwrap();
        assert_eq!(dir.text("appearance.opacity"), None);
        assert_eq!(fs::read_to_string(dir.0.join(CONFIG)).unwrap(), CONFIG_TEXT);
    }

    #[test]
    fn a_saved_preset_gives_the_same_look_again() {
        let dir = Dir::new("save");
        dir.write(CONFIG, CONFIG_TEXT);
        dir.write(
            OVERRIDES,
            "[palette.light]\naccent = \"#00ff00\"\n[shell]\nopacity = 0.8\n[shell.bar]\nposition = \"left\"\n[animations.workspace]\nstyle = \"fade\"\n",
        );
        dir.write("night.JPG", "picture");
        let picture = |scheme| (scheme == Scheme::Dark).then(|| dir.0.join("night.JPG"));
        let new = save(&dir.0, "mine", picture).unwrap();
        assert_eq!(fs::read_to_string(new.join("dark.JPG")).unwrap(), "picture");
        assert!(save(&dir.0, "mine", |_| None).is_err(), "never overwrites");
        reset(&dir.0).unwrap();
        assert_eq!(dir.text("shell.opacity"), None);
        apply(&dir.0, "mine").unwrap();
        assert_eq!(dir.text("shell.opacity").as_deref(), Some("0.8"));
        assert_eq!(
            dir.text("palette.light.accent").as_deref(),
            Some("\"#00ff00\"")
        );
        assert_eq!(dir.text("appearance.gaps_in").as_deref(), Some("5"));
        assert!(!fs::read_to_string(new.join(FILE)).unwrap().contains("Lviv"));
        assert!(list(&dir.0, true).unwrap().contains("\"active\":true"));
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        let dir = Dir::new("names");
        dir.write("preset.toml", "");
        for name in ["", "..", ".", "a/b", "../x", ".hidden"] {
            assert!(find(&dir.0, name).is_err(), "{name}");
            assert!(save(&dir.0, name, |_| None).is_err(), "{name}");
        }
    }

    #[test]
    fn pieces_cannot_run_programs() {
        let dir = Dir::new("pieces");
        dir.write(CONFIG, "[preset]\nname = \"x\"\n");
        dir.write("presets/x/preset.toml", "");
        dir.write(
            "presets/x/kitty.conf",
            "color1 #ff0000\nshell evil\nmap f1 launch evil\nbackground_opacity 0.5\ninclude /x\nfont_size 11\n",
        );
        dir.write("presets/x/kitty-light.conf", "foreground #000000\n");
        dir.write(
            "presets/x/fastfetch.jsonc",
            "{\"modules\": [{\"type\": \"Command\"}]}",
        );
        let doc = read(&dir.0.join(CONFIG)).unwrap().merged;
        let piece = |program, scheme| piece(&dir.0, &doc, program, scheme);
        assert_eq!(
            piece("kitty", Scheme::Dark).as_deref(),
            Some("color1 #ff0000\nbackground_opacity 0.5\nfont_size 11\n")
        );
        assert_eq!(
            piece("kitty", Scheme::Light).as_deref(),
            Some("foreground #000000\n")
        );
        assert_eq!(piece("fastfetch", Scheme::Dark), None);
        assert_eq!(piece("btop", Scheme::Dark), None);
    }
}
