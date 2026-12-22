//! The configuration of sora, as all its programs see it.
//!
//! `config.toml` belongs to the user and is never written. Programs put what is
//! changed in them into `overrides.toml` beside it, which has the same format and
//! wins. Colours come on top from `theme.toml`, see sora-wallpaper.

pub mod binds;
pub mod mode;
pub mod presets;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike, Value, value};

pub use mode::{Scheme, ThemeMode, minutes_now, parse_time};

pub const CONFIG: &str = "config.toml";
pub const OVERRIDES: &str = "overrides.toml";

/// `~/.config/sora`
pub fn directory() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))
        .map(|base| base.join("sora"))
}

/// What the files say together.
pub struct Layers {
    pub merged: DocumentMut,
    pub overrides: DocumentMut,
    /// `overrides.toml` cannot be read and is left out.
    pub problem: Option<String>,
}

fn parse(text: &str, name: &str) -> Result<DocumentMut, String> {
    text.parse()
        .map_err(|err| format!("{name}: parse error: {err}"))
}

/// Reads the config at `path` and the overrides beside it. A mistake in the
/// overrides must not take the user's own config away.
pub fn read(path: &Path) -> Result<Layers, String> {
    let over = fs::read_to_string(path.with_file_name(OVERRIDES)).ok();
    let base = match fs::read_to_string(path) {
        Ok(text) => parse(&text, CONFIG)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound && over.is_some() => Default::default(),
        Err(err) => return Err(err.to_string()),
    };
    let (overrides, problem) = match parse(over.as_deref().unwrap_or_default(), OVERRIDES) {
        Ok(doc) => (doc, None),
        Err(err) => (DocumentMut::new(), Some(err)),
    };
    let mut merged = base;
    merge(&mut merged, &overrides);
    Ok(Layers {
        merged,
        overrides,
        problem,
    })
}

/// Puts `over` on top of `base`. Tables are merged key by key, monitors by name
/// and binds by key combination; other lists of tables are continued.
pub fn merge(base: &mut DocumentMut, over: &DocumentMut) {
    for (key, item) in over.iter() {
        match key {
            "monitor" => merge_monitors(base, item),
            "bind" => binds::merge(base, item),
            _ => merge_item(base.as_table_mut(), key, item),
        }
    }
}

fn merge_item(base: &mut dyn TableLike, key: &str, item: &Item) {
    if let Some(old) = base.get_mut(key) {
        if let (Some(old), Some(new)) = (old.as_array_of_tables_mut(), item.as_array_of_tables()) {
            old.extend(new.iter().cloned());
            return;
        }
        if let (Some(old), Some(new)) = (old.as_table_like_mut(), item.as_table_like()) {
            for (key, item) in new.iter() {
                merge_item(old, key, item);
            }
            return;
        }
    }
    base.insert(key, item.clone());
}

/// `[[name]]`, or `[name]` as a list of one.
pub fn tables(item: Option<&Item>) -> Vec<Table> {
    match item {
        Some(Item::ArrayOfTables(list)) => list.iter().cloned().collect(),
        Some(Item::Table(table)) => vec![table.clone()],
        _ => Vec::new(),
    }
}

pub(crate) fn list(tables: Vec<Table>) -> Item {
    let mut list = ArrayOfTables::new();
    list.extend(tables);
    Item::ArrayOfTables(list)
}

fn monitor_name(table: &Table) -> &str {
    table.get("name").and_then(Item::as_str).unwrap_or("*")
}

fn merge_monitors(base: &mut DocumentMut, over: &Item) {
    let mut monitors = tables(base.get("monitor"));
    for new in tables(Some(over)) {
        let name = monitor_name(&new).to_string();
        let same = |table: &Table| monitor_name(table).eq_ignore_ascii_case(&name);
        let index = monitors.iter().position(same).unwrap_or_else(|| {
            // The first rule that fits wins, so this one goes to the front. A
            // rule for all outputs gives its scale; its size is that of a
            // nested window, and no mode of a real monitor.
            let mut own = Table::new();
            let general = monitors
                .iter()
                .find(|table| ["", "*"].contains(&monitor_name(table)));
            if let Some(scale) = general.and_then(|table| table.get("scale")) {
                own.insert("scale", scale.clone());
            }
            monitors.insert(0, own);
            0
        });
        for (key, item) in new.iter() {
            monitors[index].insert(key, item.clone());
        }
    }
    base.insert("monitor", list(monitors));
}

/// The upper layer, for changing it.
pub struct Overrides {
    /// Held until the change is written: two programs may want to at once.
    _lock: Option<fs::File>,
    path: PathBuf,
    before: String,
    pub doc: DocumentMut,
}

const HEADER: &str = "# Written by sora-settings and sora-cli; wins over config.toml.\n\
                      # Delete a line, or the file, to go back to what config.toml says.\n\n";

impl Overrides {
    /// Fails on a broken file, which then stays as it is.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let lock = fs::File::open(dir).ok().filter(|dir| dir.lock().is_ok());
        let path = dir.join(OVERRIDES);
        // Dotfiles are often links; the link has to stay one.
        let path = fs::canonicalize(&path).unwrap_or(path);
        let before = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        };
        let doc = parse(&before, OVERRIDES)?;
        Ok(Self {
            _lock: lock,
            path,
            before,
            doc,
        })
    }

    /// Writes the file if it has changed and keeps the last one as a backup.
    pub fn save(&self) -> Result<bool, String> {
        let error = |err: io::Error| format!("{}: {err}", self.path.display());
        let mut text = self.doc.to_string();
        if text == self.before {
            return Ok(false);
        }
        if self.before.is_empty() {
            text.insert_str(0, HEADER);
        } else {
            let backup = self.path.with_extension("toml.bak");
            fs::write(backup, &self.before).map_err(error)?;
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(error)?;
        }
        let temporary = self
            .path
            .with_extension(format!("toml.{}", std::process::id()));
        fs::write(&temporary, text).map_err(error)?;
        fs::rename(&temporary, &self.path).map_err(error)?;
        Ok(true)
    }

    /// `section.key`, `section.table.key` or `monitor.NAME.key`.
    pub fn set(&mut self, key: &str, new: Value) -> Result<(), String> {
        let parts = split(key)?;
        if let ["monitor", name, key] = parts[..] {
            let mut monitors = tables(self.doc.get("monitor"));
            let index = monitors.iter().position(|t| monitor_name(t) == name);
            let index = index.unwrap_or_else(|| {
                let mut table = Table::new();
                table.insert("name", value(name));
                monitors.push(table);
                monitors.len() - 1
            });
            monitors[index].insert(key, value(new));
            self.doc.insert("monitor", list(monitors));
            return Ok(());
        }
        let (last, sections) = parts.split_last().ok_or("empty key")?;
        let mut table: &mut dyn TableLike = self.doc.as_table_mut();
        for section in sections {
            table = table
                .entry(section)
                .or_insert_with(|| {
                    let mut table = Table::new();
                    // `[input]` alone above `[input.mouse]` says nothing.
                    table.set_implicit(true);
                    Item::Table(table)
                })
                .as_table_like_mut()
                .ok_or_else(|| format!("{section} is not a section"))?;
        }
        match table.get_mut(last) {
            // Keeps a comment behind the old value.
            Some(Item::Value(old)) => {
                let decor = old.decor().clone();
                *old = new;
                *old.decor_mut() = decor;
            }
            _ => {
                table.insert(last, value(new));
            }
        }
        Ok(())
    }

    pub fn unset(&mut self, key: &str) -> Result<(), String> {
        let parts = split(key)?;
        if let ["monitor", name, key] = parts[..] {
            let mut monitors = tables(self.doc.get("monitor"));
            for monitor in monitors.iter_mut().filter(|t| monitor_name(t) == name) {
                monitor.remove(key);
            }
            monitors.retain(|table| table.iter().any(|(key, _)| key != "name"));
            if monitors.is_empty() {
                self.doc.remove("monitor");
            } else {
                self.doc.insert("monitor", list(monitors));
            }
            return Ok(());
        }
        remove(self.doc.as_table_mut(), &parts);
        Ok(())
    }
}

fn remove(table: &mut dyn TableLike, parts: &[&str]) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    if rest.is_empty() {
        table.remove(first);
    } else if let Some(inner) = table.get_mut(first).and_then(Item::as_table_like_mut) {
        remove(inner, rest);
        if inner.is_empty() {
            table.remove(first);
        }
    }
}

fn split(key: &str) -> Result<Vec<&str>, String> {
    let parts: Vec<&str> = key.split('.').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-*".contains(c))
    };
    if parts.len() < 2 || !parts.iter().all(plain) {
        return Err(format!("{key}: expected SECTION.KEY"));
    }
    Ok(parts)
}

/// Looks up `section.key`.
pub fn get<'a>(doc: &'a DocumentMut, key: &str) -> Option<&'a Item> {
    let mut item = doc.as_item();
    for part in key.split('.') {
        item = item.get(part)?;
    }
    Some(item)
}

/// The item as JSON, for programs written in QML.
pub fn json(item: &Item) -> String {
    fn members<'a>(entries: impl Iterator<Item = (&'a str, String)>) -> String {
        let members: Vec<String> = entries.map(|(k, v)| format!("{}:{v}", quote(k))).collect();
        format!("{{{}}}", members.join(","))
    }
    fn from_value(value: &Value) -> String {
        match value {
            Value::String(text) => quote(text.value()),
            Value::Integer(number) => number.value().to_string(),
            Value::Float(number) if number.value().is_finite() => number.value().to_string(),
            Value::Float(_) => "null".to_string(),
            Value::Boolean(flag) => flag.value().to_string(),
            Value::Datetime(date) => quote(&date.value().to_string()),
            Value::Array(array) => {
                let items: Vec<String> = array.iter().map(from_value).collect();
                format!("[{}]", items.join(","))
            }
            Value::InlineTable(table) => members(table.iter().map(|(k, v)| (k, from_value(v)))),
        }
    }
    match item {
        Item::None => "null".to_string(),
        Item::Value(value) => from_value(value),
        Item::Table(table) => members(table.iter().map(|(k, v)| (k, json(v)))),
        Item::ArrayOfTables(list) => {
            let items: Vec<String> = list
                .iter()
                .map(|table| members(table.iter().map(|(k, v)| (k, json(v)))))
                .collect();
            format!("[{}]", items.join(","))
        }
    }
}

/// A JSON string.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merged(base: &str, over: &str) -> DocumentMut {
        let mut doc = base.parse().unwrap();
        merge(&mut doc, &over.parse().unwrap());
        doc
    }

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let dir = env::temp_dir().join(format!("sora-config-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn overrides_win_key_by_key() {
        let doc = merged(
            "[appearance]\nborder_radius = 0\ngaps_in = 8\n[input.mouse]\naccel = 1.0\n\
             [animations.curves]\ntide = { damping = 0.8, stiffness = 340 }\n\
             [[window_rule]]\napp_id = \"a\"\n",
            "[appearance]\nborder_radius = 12\n[input.touchpad]\naccel = 2.0\n\
             [animations.curves]\ntide = { damping = 0.5 }\n\
             [[window_rule]]\napp_id = \"b\"\n",
        );
        let int = |key| get(&doc, key).and_then(Item::as_integer);
        assert_eq!(int("appearance.border_radius"), Some(12));
        assert_eq!(int("appearance.gaps_in"), Some(8));
        assert_eq!(int("animations.curves.tide.stiffness"), Some(340));
        assert!(get(&doc, "input.mouse.accel").is_some());
        assert!(get(&doc, "input.touchpad.accel").is_some());
        assert_eq!(tables(doc.get("window_rule")).len(), 2);
    }

    #[test]
    fn monitors_are_merged_by_name() {
        let over = "[[monitor]]\nname = \"eDP-1\"\nrefresh = 60\n";
        let doc = merged(
            "[[monitor]]\nname = \"eDP-1\"\nrefresh = 120\nscale = 1.5\n",
            over,
        );
        let monitors = tables(doc.get("monitor"));
        assert_eq!(monitors.len(), 1);
        assert_eq!(monitors[0]["refresh"].as_integer(), Some(60));
        assert_eq!(monitors[0]["scale"].as_float(), Some(1.5));

        // A rule for the nested window gives no size to a real monitor.
        let doc = merged("[monitor]\nname = \"*\"\nwidth = 1280\nscale = 2.0\n", over);
        let monitors = tables(doc.get("monitor"));
        assert_eq!(monitor_name(&monitors[0]), "eDP-1");
        assert_eq!(monitors[0]["scale"].as_float(), Some(2.0));
        assert!(monitors[0].get("width").is_none());
        assert_eq!(monitors.len(), 2);
    }

    #[test]
    fn changes_go_to_the_overrides_only() {
        let dir = Dir::new("set");
        let config = "# mine\n[appearance]\nborder_radius = 0 # square\n";
        fs::write(dir.0.join(CONFIG), config).unwrap();
        let mut over = Overrides::open(&dir.0).unwrap();
        over.set("appearance.border_radius", 9.into()).unwrap();
        over.set("input.touchpad.accel", 1.5.into()).unwrap();
        over.set("monitor.eDP-1.scale", 1.25.into()).unwrap();
        over.set("shell.city", "Львів \"x\"".into()).unwrap();
        assert!(over.set("nosection", 1.into()).is_err());
        assert!(over.save().unwrap());
        drop(over);

        let layers = read(&dir.0.join(CONFIG)).unwrap();
        let string = |key| get(&layers.merged, key).unwrap().to_string();
        assert_eq!(string("appearance.border_radius").trim(), "9");
        assert_eq!(
            get(&layers.merged, "shell.city").and_then(Item::as_str),
            Some("Львів \"x\"")
        );
        assert_eq!(fs::read_to_string(dir.0.join(CONFIG)).unwrap(), config);
        let text = fs::read_to_string(dir.0.join(OVERRIDES)).unwrap();
        assert!(text.starts_with("# Written by"), "{text}");
        assert!(!text.contains("[input]"), "{text}");

        let mut over = Overrides::open(&dir.0).unwrap();
        assert!(!over.save().unwrap(), "nothing has changed");
        over.unset("input.touchpad.accel").unwrap();
        over.unset("monitor.eDP-1.scale").unwrap();
        over.unset("shell.nothing").unwrap();
        over.save().unwrap();
        let new = fs::read_to_string(dir.0.join(OVERRIDES)).unwrap();
        assert!(
            !new.contains("touchpad") && !new.contains("monitor"),
            "{new}"
        );
        assert!(new.contains("city"));
        assert_eq!(
            fs::read_to_string(dir.0.join("overrides.toml.bak")).unwrap(),
            text
        );
    }

    #[test]
    fn a_broken_file_is_left_out_and_never_overwritten() {
        let dir = Dir::new("broken");
        fs::write(dir.0.join(CONFIG), "[general]\ngap = 3\n").unwrap();
        fs::write(dir.0.join(OVERRIDES), "[general\n").unwrap();
        let layers = read(&dir.0.join(CONFIG)).unwrap();
        assert!(layers.problem.is_some());
        assert!(get(&layers.merged, "general.gap").is_some());
        assert!(Overrides::open(&dir.0).is_err());

        fs::write(dir.0.join(CONFIG), "nope nope").unwrap();
        assert!(read(&dir.0.join(CONFIG)).is_err());
    }

    #[test]
    fn json_is_escaped() {
        let doc = merged(
            "a = \"q\\\"\\n\\\\\"\nb = [1, 2.5, true]\n[c]\nd = 1\n[[e]]\nf = {g=1}\n",
            "",
        );
        assert_eq!(
            json(doc.as_item()),
            r#"{"a":"q\"\u000a\\","b":[1,2.5,true],"c":{"d":1},"e":[{"f":{"g":1}}]}"#
        );
    }
}
