//! Makes other programs use the generated colours. Only on request, one by one:
//! these are the user's own files. Each gets one line that includes ours, or loses it.

use std::{
    env, fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::{Result, session_processes};

struct App {
    name: &'static str,
    /// Any of them installed; none: always there.
    programs: &'static [&'static str],
    /// Below ~/.config, and the generated file for it.
    files: &'static [(&'static str, &'static str)],
    how: How,
}

#[derive(Clone, Copy)]
enum How {
    /// The last line; `{}` is the generated file.
    Last(&'static str),
    /// Behind the last @import.
    Css,
    Alacritty,
    /// `[Appearance]` of qt5ct and qt6ct.
    Qt,
}

const APPS: &[App] = &[
    App {
        name: "gtk",
        programs: &[],
        files: &[
            ("gtk-3.0/gtk.css", "gtk.css"),
            ("gtk-4.0/gtk.css", "gtk.css"),
        ],
        how: How::Css,
    },
    App {
        name: "qt",
        programs: &["qt6ct", "qt5ct"],
        files: &[
            ("qt6ct/qt6ct.conf", "qt6ct.conf"),
            ("qt5ct/qt5ct.conf", "qt5ct.conf"),
        ],
        how: How::Qt,
    },
    App {
        name: "kitty",
        programs: &["kitty"],
        files: &[("kitty/kitty.conf", "kitty.conf")],
        how: How::Last("include {}"),
    },
    App {
        name: "foot",
        programs: &["foot"],
        files: &[("foot/foot.ini", "foot.ini")],
        // Whatever section comes before.
        how: How::Last("[main]\ninclude={}"),
    },
    App {
        name: "alacritty",
        programs: &["alacritty"],
        files: &[("alacritty/alacritty.toml", "alacritty.toml")],
        how: How::Alacritty,
    },
    App {
        name: "ghostty",
        programs: &["ghostty"],
        files: &[("ghostty/config", "ghostty")],
        how: How::Last("config-file = {}"),
    },
    App {
        name: "fuzzel",
        programs: &["fuzzel"],
        files: &[("fuzzel/fuzzel.ini", "fuzzel.ini")],
        how: How::Last("[main]\ninclude={}"),
    },
];

fn installed(program: &str) -> bool {
    env::var_os("PATH")
        .is_some_and(|path| env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// Whether a line that counts names the generated file, as an absolute path or not.
fn uses(text: &str, ours: &str) -> bool {
    text.lines().any(|line| names(line, ours))
}

fn names(line: &str, ours: &str) -> bool {
    let line = line.trim();
    !line.starts_with(['#', ';'])
        && !line.starts_with("/*")
        && line.contains(&format!("sora/theme/{ours}"))
}

/// `text` with or without our colours; `file` is the generated file.
fn edit(text: &str, how: How, ours: &str, file: &Path, on: bool) -> Result<String> {
    let path = file
        .to_str()
        .ok_or("the path of the configuration is not UTF-8")?;
    if let How::Alacritty = how {
        return alacritty(text, ours, path, on);
    }
    if uses(text, ours) == on {
        return Ok(text.to_string());
    }
    let mut lines: Vec<&str> = text.lines().collect();
    let added;
    match (how, on) {
        (How::Qt, _) => return Ok(qt(text, path, on)),
        (_, false) => {
            // With the section that was opened just for it.
            for at in (0..lines.len()).rev() {
                if lines.get(at).is_some_and(|line| names(line, ours)) {
                    lines.remove(at);
                    let alone = lines
                        .get(at)
                        .is_none_or(|next| next.trim().starts_with('['));
                    if at > 0 && lines[at - 1].trim() == "[main]" && alone {
                        lines.remove(at - 1);
                    }
                }
            }
        }
        (How::Css, true) => {
            added = format!("@import url(\"file://{path}\");");
            // An import behind a rule does not count.
            let at = (lines.iter()).rposition(|line| line.trim().starts_with("@import"));
            lines.insert(at.map_or(0, |at| at + 1), &added);
        }
        (How::Last(line), true) => {
            added = line.replace("{}", path);
            lines.extend(added.lines());
        }
        (How::Alacritty, _) => unreachable!("handled above"),
    }
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    Ok(text)
}

fn alacritty(text: &str, ours: &str, path: &str, on: bool) -> Result<String> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|err| format!("alacritty.toml: {err}"))?;
    let new = Item::Table(Table::new());
    let general = (doc
        .as_table_mut()
        .entry("general")
        .or_insert(new)
        .as_table_like_mut())
    .ok_or("alacritty.toml: general is not a table")?;
    let mut import = general
        .get("import")
        .and_then(Item::as_array)
        .cloned()
        .unwrap_or_else(Array::new);
    import.retain(|item| !item.as_str().is_some_and(|text| names(text, ours)));
    if on {
        import.push(path);
    }
    if import.is_empty() {
        general.remove("import");
    } else {
        general.insert("import", value(import));
    }
    if general.is_empty() {
        doc.remove("general");
    }
    Ok(doc.to_string())
}

fn qt(text: &str, path: &str, on: bool) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = lines.iter().position(|line| line.trim() == "[Appearance]");
    let start = header.unwrap_or_else(|| {
        lines.push("[Appearance]".to_string());
        lines.len() - 1
    }) + 1;
    let own = |line: &String| {
        ["color_scheme_path", "custom_palette"].iter().any(|key| {
            line.split('=')
                .next()
                .is_some_and(|name| name.trim() == *key)
        })
    };
    let end = (lines[start..].iter())
        .position(|line| line.trim().starts_with('['))
        .map_or(lines.len(), |at| start + at);
    let mut section: Vec<String> = lines[start..end]
        .iter()
        .filter(|line| !own(line))
        .cloned()
        .collect();
    if on {
        section.insert(0, format!("color_scheme_path={path}"));
    }
    section.insert(0, format!("custom_palette={on}"));
    lines.splice(start..end, section);
    lines.join("\n") + "\n"
}

fn below<'a>(config: &'a Path, app: &'a App) -> impl Iterator<Item = (PathBuf, &'static str)> + 'a {
    let home = config.parent().unwrap_or(config);
    app.files
        .iter()
        .map(|(file, ours)| (home.join(file), *ours))
}

pub fn is_on(config: &Path, name: &str) -> bool {
    APPS.iter().find(|app| app.name == name).is_some_and(|app| {
        below(config, app)
            .any(|(file, ours)| fs::read_to_string(file).is_ok_and(|text| uses(&text, ours)))
    })
}

/// `NAME on|off|missing`, a line for each program.
pub fn list(config: &Path) -> String {
    APPS.iter()
        .map(|app| {
            let there = app.programs.is_empty() || app.programs.iter().any(|name| installed(name));
            let state = match (there, is_on(config, app.name)) {
                (_, true) => "on",
                (true, false) => "off",
                (false, false) => "missing",
            };
            format!("{} {state}\n", app.name)
        })
        .collect()
}

pub fn set(config: &Path, name: &str, on: bool) -> Result<()> {
    let app = APPS.iter().find(|app| app.name == name).ok_or_else(|| {
        let names: Vec<_> = APPS.iter().map(|app| app.name).collect();
        format!("unknown program {name}; there are: {}", names.join(", "))
    })?;
    if on && name == "foot" {
        // Before 1.26 the section of the colours had another name.
        let good = Command::new("foot")
            .arg("--check-config")
            .arg("-c")
            .arg(config.join("theme/foot.ini"))
            .stderr(Stdio::null())
            .status();
        if !good.is_ok_and(|status| status.success()) {
            return Err("this version of foot does not understand the colours".to_string());
        }
    }
    // All of them first: a file that cannot be changed changes none.
    let mut changes = Vec::new();
    for (file, ours) in below(config, app) {
        let error = |err: &dyn std::fmt::Display| format!("{}: {err}", file.display());
        let old = match fs::read_to_string(&file) {
            Ok(text) => Some(text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => return Err(error(&err)),
        };
        if old.is_none() && !on {
            continue;
        }
        let text = old.clone().unwrap_or_default();
        let new = edit(&text, app.how, ours, &config.join("theme").join(ours), on)?;
        if new != text {
            changes.push((file, old, new));
        }
    }
    for (file, old, new) in changes {
        let error = |err: std::io::Error| format!("{}: {err}", file.display());
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(error)?;
        }
        let mut backup = file.clone().into_os_string();
        backup.push(".before-sora");
        let backup = PathBuf::from(backup);
        if let Some(old) = old
            && !backup.exists()
        {
            fs::write(backup, old).map_err(error)?;
        }
        // Not a rename: the file may be a link into somebody's dotfiles.
        fs::write(&file, new).map_err(error)?;
    }
    Ok(())
}

/// foot does not read its configuration again: say it in every terminal of it.
pub fn tell_foot(escapes: &str) {
    let feet = session_processes("foot", None);
    let Ok(entries) = fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        if let Some(tty) = terminal(&stat, &feet) {
            // A stopped terminal must not stop us.
            let file = fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
                .open(format!("/dev/pts/{tty}"));
            if let Ok(mut file) = file {
                let _ = file.write_all(escapes.as_bytes());
            }
        }
    }
}

/// The pseudo terminal of a process that one of `parents` has started.
fn terminal(stat: &str, parents: &[i32]) -> Option<u32> {
    // The name in the parentheses may hold anything.
    let (_, rest) = stat.rsplit_once(')')?;
    let mut fields = rest.split_whitespace().skip(1);
    let parent: i32 = fields.next()?.parse().ok()?;
    let tty: u32 = fields.nth(2)?.parse().ok()?;
    let (major, minor) = (tty >> 8 & 0xfff, tty & 0xff | tty >> 12 & 0xfff00);
    (parents.contains(&parent) && (136..144).contains(&major)).then(|| minor + (major - 136) * 256)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_and_go_without_a_trace() {
        let old = [
            "",
            "font=mono\n[key-bindings]\na=b\n",
            "@import 'colors.css';\nwindow { color: red; }\n",
        ];
        for app in APPS
            .iter()
            .filter(|app| !matches!(app.how, How::Qt | How::Alacritty))
        {
            let ours = app.files[0].1;
            let file = Path::new("/home/x/.config/sora/theme").join(ours);
            for old in old {
                let new = edit(old, app.how, ours, &file, true).unwrap();
                assert!(uses(&new, ours), "{new}");
                assert_eq!(edit(&new, app.how, ours, &file, true).unwrap(), new);
                assert_eq!(
                    edit(&new, app.how, ours, &file, false).unwrap(),
                    old,
                    "{new}"
                );
            }
        }
        let css = edit(
            old[2],
            How::Css,
            "gtk.css",
            Path::new("/c/sora/theme/gtk.css"),
            true,
        )
        .unwrap();
        assert_eq!(
            css.lines().nth(1),
            Some("@import url(\"file:///c/sora/theme/gtk.css\");")
        );
        assert!(!uses(
            "# include ~/.config/sora/theme/kitty.conf",
            "kitty.conf"
        ));
    }

    #[test]
    fn alacritty_keeps_its_other_imports() {
        let file = Path::new("/c/sora/theme/alacritty.toml");
        let old = "# mine\n[general]\nimport = [\"a.toml\"]\n[font]\nsize = 9\n";
        let edit = |text: &str, on| edit(text, How::Alacritty, "alacritty.toml", file, on).unwrap();
        let new = edit(old, true);
        assert!(
            new.contains("\"a.toml\", \"/c/sora/theme/alacritty.toml\""),
            "{new}"
        );
        assert_eq!(edit(&edit(&new, true), false), old);
        assert_eq!(edit(&edit("", true), false), "");
    }

    #[test]
    fn qt_gets_its_two_keys() {
        let old = "[Appearance]\nstyle=Fusion\ncustom_palette=false\n[Fonts]\na=b\n";
        let new = qt(old, "/c/sora/theme/qt6ct.conf", true);
        assert_eq!(
            new,
            "[Appearance]\ncustom_palette=true\ncolor_scheme_path=/c/sora/theme/qt6ct.conf\nstyle=Fusion\n[Fonts]\na=b\n"
        );
        assert!(!qt(&new, "", false).contains("sora"));
        assert!(qt("", "/x", true).starts_with("[Appearance]\ncustom_palette=true\n"));
    }

    #[test]
    fn the_terminal_of_a_child_is_found() {
        let stat = "42 (a) b) S 7 42 42 34819 42 4194304";
        assert_eq!(terminal(stat, &[7]), Some(3));
        assert_eq!(terminal(stat, &[8]), None);
        assert_eq!(terminal("42 (x) S 7 42 42 0 -1", &[7]), None);
    }
}
