//! sora-config: changes settings without touching config.toml.

use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

use sora_config::{CONFIG, Overrides, binds, directory, get, json, merge, presets, quote, read};
use toml_edit::{DocumentMut, Item, Table, Value};

const USAGE: &str = "usage: sora-config COMMAND
  get KEY              print a setting, like appearance.gaps_in
  set KEY VALUE...     change settings; quoted, a value is always text
  unset KEY...         back to what config.toml says
  bind OLD NEW         move a key combination, like super+q super+shift+q
  bind-reset           forget all moved combinations
  preset list          the presets; * is in use
  preset apply NAME    look like this preset
  preset save NAME     make a preset of how it looks now
  preset reset         look as config.toml says
  dump                 everything as JSON, for sora-settings
A screen is monitor.NAME.KEY, like monitor.eDP-1.scale.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = directory()
        .ok_or("HOME is not set".to_string())
        .and_then(|dir| run(&dir, &args));
    match result {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run(dir: &Path, args: &[&str]) -> Result<String, String> {
    let config = dir.join(CONFIG);
    match args {
        ["get", key] => {
            let layers = read(&config)?;
            let item = get(&layers.merged, key).ok_or(format!("{key} is not set"))?;
            Ok(match item.as_str() {
                Some(text) => text.to_string(),
                None => json(item),
            })
        }
        ["set", pairs @ ..] if !pairs.is_empty() && pairs.len().is_multiple_of(2) => {
            change(dir, |over| {
                pairs.as_chunks().0.iter().try_for_each(|[key, text]| {
                    let value = match text.parse() {
                        // `20:00` is a time in TOML, but text to everybody here.
                        Ok(Value::Datetime(_)) | Err(_) => Value::from(*text),
                        Ok(value) => value,
                    };
                    over.set(key, value)
                })
            })
        }
        ["unset", keys @ ..] if !keys.is_empty() => {
            change(dir, |over| keys.iter().try_for_each(|key| over.unset(key)))
        }
        ["bind", old, new] => {
            let base = base(&config)?;
            change(dir, |over| binds::change(&base, over, old, new))
        }
        ["bind-reset"] => change(dir, |over| {
            over.doc.remove("bind");
            Ok(())
        }),
        ["preset", "list"] => presets::list(dir, false),
        ["preset", "list", "--json"] => presets::list(dir, true),
        ["preset", "apply", name] => {
            presets::apply(dir, name)?;
            // sora does this when something has changed. Here it also counts when
            // only the wallpaper was picked by hand since.
            if env::var_os("WAYLAND_DISPLAY").is_some() {
                let _ = Command::new(sibling("sora-wallpaper"))
                    .arg("restore")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
            Ok(String::new())
        }
        ["preset", "save", name] => {
            presets::save(dir, name, wallpaper).map(|dir| dir.display().to_string())
        }
        ["preset", "reset"] => presets::reset(dir).map(|()| String::new()),
        ["dump"] => dump(&config),
        _ => Err(USAGE.to_string()),
    }
}

/// Our programs are installed together.
fn sibling(name: &str) -> PathBuf {
    env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(name))
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// The picture in use for light or dark.
fn wallpaper(scheme: sora_config::Scheme) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let output = Command::new(sibling("sora-wallpaper"))
        .args(["current", scheme.name()])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let mut path = output.stdout;
    path.pop();
    (output.status.success() && !path.is_empty())
        .then(|| PathBuf::from(std::ffi::OsString::from_vec(path)))
}

fn change(
    dir: &Path,
    edit: impl FnOnce(&mut Overrides) -> Result<(), String>,
) -> Result<String, String> {
    let mut overrides = Overrides::open(dir)?;
    edit(&mut overrides)?;
    overrides.save().map(|_| String::new())
}

/// config.toml alone; a missing one is empty.
fn base(config: &Path) -> Result<DocumentMut, String> {
    match std::fs::read_to_string(config) {
        Ok(text) => text.parse().map_err(|err| format!("{CONFIG}: {err}")),
        Err(_) => Ok(DocumentMut::new()),
    }
}

fn dump(config: &Path) -> Result<String, String> {
    // Settings must open even when there is something to repair.
    let (base, mut problem) = match base(config) {
        Ok(base) => (base, None),
        Err(err) => (DocumentMut::new(), Some(err)),
    };
    let dir = config.parent().unwrap_or(Path::new("."));
    let overrides = match Overrides::open(dir) {
        Ok(overrides) => overrides.doc,
        Err(err) => {
            problem = problem.or(Some(err));
            DocumentMut::new()
        }
    };
    let mut merged = base;
    merge(&mut merged, &overrides);

    let own: Vec<String> = sora_config::tables(overrides.get("bind"))
        .iter()
        .map(binds::combination)
        .collect();
    let bind = |table: &Table| {
        let combination = binds::combination(table);
        format!(
            "{{\"combination\":{},\"does\":{},\"action\":{},\"changed\":{}}}",
            quote(&combination),
            quote(&binds::describe(table)),
            quote(table.get("action").and_then(Item::as_str).unwrap_or("")),
            own.contains(&combination)
        )
    };
    let list: Vec<String> = binds::of(&merged).iter().map(bind).collect();
    let keys: Vec<String> = binds::KEYS
        .iter()
        .map(|(name, code)| format!("\"{code}\":{}", quote(name)))
        .collect();
    merged.remove("bind");
    Ok(format!(
        "{{\"config\":{},\"overrides\":{},\"binds\":[{}],\"keys\":{{{}}},\"problem\":{}}}",
        json(merged.as_item()),
        json(overrides.as_item()),
        list.join(","),
        keys.join(","),
        problem.map_or("null".to_string(), |text| quote(&text)),
    ))
}
