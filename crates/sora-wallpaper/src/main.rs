//! sora-wallpaper: sets the wallpaper and makes the colours follow it.
//!
//! swaybg draws the picture, a small Quickshell program the video above it. The compositor only sees `theme.toml`, a file with
//! colours that it reads on top of its own config.

mod library;
mod palette;
mod theme;

use std::{
    env, fs,
    io::{BufRead, Write},
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

use palette::Palette;

const USAGE: &str = "usage: sora-wallpaper COMMAND
  pick       choose a wallpaper from a carousel of thumbnails
  set FILE   use this picture or video
  random     use another picture from the folder
  restore    use the last chosen picture again (for [autostart])
  current    print the picture in use
  preview    for the picker: show the colours of the pictures named on stdin,
             put the old ones back on an empty line and at the end
  list       print all pictures: current (0/1), path, thumbnail";

/// swaybg does not tell when the picture is on the screen.
const DRAW_TIME: Duration = Duration::from_millis(1000);

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = Setup::load().and_then(|setup| {
        match (
            args.first().and_then(|a| a.to_str()),
            args.get(1),
            args.len(),
        ) {
            (Some("pick"), None, _) => pick(&setup.options),
            (Some("set"), Some(file), 2) => setup.set(Path::new(file)),
            (Some("random"), None, _) => setup.random(),
            (Some("restore"), None, _) => setup.restore(),
            (Some("current"), None, _) => {
                println!(
                    "{}",
                    setup.current().ok_or("no wallpaper chosen yet")?.display()
                );
                Ok(())
            }
            (Some("preview"), None, _) => setup.preview(),
            (Some("list"), None, _) => setup.list(),
            _ => Err(USAGE.to_string()),
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("sora-wallpaper: {err}");
            ExitCode::FAILURE
        }
    }
}

struct Setup {
    /// `~/.config/sora`
    config: PathBuf,
    /// Remembers the chosen picture.
    state: PathBuf,
    cache: PathBuf,
    options: Options,
}

/// `[wallpaper]` in config.toml, and the window frame for the picker.
#[derive(Debug, PartialEq)]
struct Options {
    directory: PathBuf,
    default: Option<PathBuf>,
    theme: bool,
    on_change: Option<String>,
    border_width: i64,
    border_radius: i64,
}

impl Options {
    fn parse(text: &str, home: &Path) -> Self {
        let doc = text
            .parse::<toml_edit::DocumentMut>()
            .unwrap_or_else(|err| {
                eprintln!("sora-wallpaper: config ignored: {err}");
                Default::default()
            });
        let get = |key: &str| doc.get("wallpaper").and_then(|section| section.get(key));
        let string = |key| get(key).and_then(|v| v.as_str()).filter(|v| !v.is_empty());
        let path = |key| {
            string(key).map(|text| match text.strip_prefix("~/") {
                Some(rest) => home.join(rest),
                None => PathBuf::from(text),
            })
        };
        let number = |section: &str, key: &str| doc.get(section)?.get(key)?.as_integer();
        Self {
            directory: path("directory").unwrap_or_else(|| home.join("Pictures/Wallpapers")),
            default: path("default"),
            theme: get("theme").and_then(|v| v.as_bool()).unwrap_or(true),
            on_change: string("on_change").map(str::to_string),
            // Names, defaults and limits as in sora itself.
            border_width: number("appearance", "border_width")
                .or_else(|| number("decoration", "border_width"))
                .map_or(2, |width| width.clamp(0, 32)),
            border_radius: number("appearance", "border_radius")
                .map_or(10, |radius| radius.clamp(0, 128)),
        }
    }
}

impl Setup {
    fn load() -> Result<Self> {
        let home = PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?);
        let base = |variable, default| {
            env::var_os(variable)
                .filter(|value| !value.is_empty())
                .map_or_else(|| home.join(default), PathBuf::from)
                .join("sora")
        };
        let config = base("XDG_CONFIG_HOME", ".config");
        let text = fs::read_to_string(config.join("config.toml")).unwrap_or_default();
        let setup = Self {
            options: Options::parse(&text, &home),
            config,
            state: base("XDG_STATE_HOME", ".local/state"),
            cache: base("XDG_CACHE_HOME", ".cache").join("wallpapers"),
        };
        for dir in [&setup.state, &setup.cache] {
            fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
        }
        Ok(setup)
    }

    /// The picture that `restore` shows, as a real path.
    fn current(&self) -> Option<PathBuf> {
        [self.chosen(), self.options.default.clone()]
            .into_iter()
            .flatten()
            .find_map(|path| fs::canonicalize(path).ok())
    }

    fn chosen(&self) -> Option<PathBuf> {
        let bytes = fs::read(self.state.join("wallpaper")).ok()?;
        (!bytes.is_empty()).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(&bytes)))
    }

    fn set(&self, file: &Path) -> Result<()> {
        let file = fs::canonicalize(file).map_err(|err| format!("{}: {err}", file.display()))?;
        self.show(&file)?;
        fs::write(self.state.join("wallpaper"), file.as_os_str().as_bytes())
            .map_err(|err| format!("cannot remember the wallpaper: {err}"))
    }

    fn random(&self) -> Result<()> {
        let current = self.current();
        let mut pictures = library::pictures(&self.options.directory);
        pictures.retain(|path| fs::canonicalize(path).ok() != current);
        // Skips broken files instead of failing on them.
        while !pictures.is_empty() {
            let picture = pictures.swap_remove(random_number() % pictures.len());
            if library::thumbnail(&self.cache, &picture).is_some() {
                return self.set(&picture);
            }
        }
        Err(format!(
            "no other pictures in {}",
            self.options.directory.display()
        ))
    }

    fn restore(&self) -> Result<()> {
        let mut last = "no wallpaper chosen yet".to_string();
        for picture in [self.chosen(), self.options.default.clone()]
            .into_iter()
            .flatten()
        {
            match self.show(&picture) {
                Ok(()) => return Ok(()),
                Err(err) => last = err,
            }
        }
        Err(last)
    }

    fn list(&self) -> Result<()> {
        let current = self.current();
        let pictures = library::pictures(&self.options.directory);
        let mut out = std::io::stdout();
        library::thumbnails(&self.cache, &pictures, |path, thumbnail| {
            // The picker reads lines of UTF-8.
            let Some(name) = path
                .to_str()
                .filter(|name| !name.contains(char::is_control))
            else {
                return;
            };
            let real = fs::canonicalize(path).ok();
            let marked = u8::from(real.is_some() && real == current);
            // The picker may be closed before the list is complete.
            let _ = writeln!(out, "{marked}\t{name}\t{}", thumbnail.display());
        });
        Ok(())
    }

    /// Answers every line, so that the picker knows when nothing is written any
    /// more. The end of the input also comes when the picker crashes.
    fn preview(&self) -> Result<()> {
        // Quickshell terminates its children; the old colours must come back.
        // SAFETY: ignoring a signal installs no handler.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
        let lock = || lock(&self.state.join("wallpaper.lock"));
        let mut preview = theme::Preview::new(&self.config);
        let current = self.current();
        let mut out = std::io::stdout();
        for line in std::io::stdin().lock().lines().map_while(|line| line.ok()) {
            if self.options.theme {
                let picture = Path::new(&line);
                let result = if line.is_empty() {
                    lock().and_then(|_lock| preview.restore().map_err(|err| err.to_string()))
                } else {
                    self.palette(picture).and_then(|palette| {
                        let _lock = lock()?;
                        // The lock screen keeps the wallpaper that is in use.
                        let files = theme::files(&palette, current.as_deref().unwrap_or(picture));
                        preview.show(files).map_err(|err| err.to_string())
                    })
                };
                if let Err(err) = result {
                    eprintln!("sora-wallpaper: preview: {err}");
                }
            }
            if writeln!(out, "done").is_err() {
                break;
            }
        }
        let _lock = lock()?;
        preview.restore().map_err(|err| err.to_string())
    }

    fn palette(&self, picture: &Path) -> Result<Palette> {
        let error = |what: &str| format!("{}: {what}", picture.display());
        let thumbnail = library::thumbnail(&self.cache, picture).ok_or_else(|| {
            error(if library::is_video(picture) {
                "not a readable video (this needs ffmpeg)"
            } else {
                "not a readable JPEG, PNG or WebP picture"
            })
        })?;
        let pixels = library::open(&thumbnail).map_err(|err| error(&err.to_string()))?;
        Ok(Palette::from_picture(&pixels))
    }

    fn show(&self, picture: &Path) -> Result<()> {
        let error = |what: &str| format!("{}: {what}", picture.display());
        let palette = self.palette(picture)?;
        // Two calls at once would each stop the other's swaybg.
        let _lock = lock(&self.state.join("wallpaper.lock"))?;

        // Not every system has a WebP loader for swaybg.
        let mut drawn = picture.to_path_buf();
        if library::is_video(picture) {
            drawn = library::still(&self.cache, picture).ok_or_else(|| error("unreadable"))?;
        } else if picture
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("webp"))
        {
            drawn =
                library::cached(&self.cache, picture, "png").ok_or_else(|| error("unreadable"))?;
            if !drawn.exists() {
                library::open(picture)
                    .and_then(|pixels| library::save(&pixels, &drawn))
                    .map_err(|err| error(&err.to_string()))?;
            }
        }

        let mut old = session_processes("swaybg", None);
        old.extend(session_processes("quickshell", Some(VIDEO)));
        let mut swaybg = Command::new("swaybg")
            .args(["-m", "fill", "-i"])
            .arg(&drawn)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|err| format!("cannot start swaybg: {err}"))?;

        if self.options.theme {
            // The lock screen shows a picture, not a video.
            let still = if library::is_video(picture) {
                &drawn
            } else {
                picture
            };
            let files = theme::files(&palette, still);
            let changed = theme::write(&self.config, &files)
                .map_err(|err| format!("{}: {err}", self.config.display()))?;
            if changed {
                for kitty in session_processes("kitty", None) {
                    signal(kitty, libc::SIGUSR1);
                }
            }
        }
        if let Some(command) = &self.options.on_change {
            let status = Command::new("sh")
                .args(["-c", command])
                .env("WALLPAPER", picture)
                .stdout(Stdio::null())
                .status();
            if !status.is_ok_and(|status| status.success()) {
                eprintln!("sora-wallpaper: on_change failed: {command}");
            }
        }

        // The old picture stays below the new one until that is drawn.
        std::thread::sleep(DRAW_TIME);
        if let Ok(Some(status)) = swaybg.try_wait() {
            return Err(format!("swaybg stopped ({status})"));
        }
        for process in old {
            signal(process, libc::SIGTERM);
        }
        if library::is_video(picture) {
            // After swaybg, or it would be below the still picture.
            play(picture)?;
        }
        Ok(())
    }
}

/// Marks the process that plays a video, among all others called quickshell.
const VIDEO: &str = "SORA_WALLPAPER_VIDEO";

fn quickshell_program(name: &str) -> Result<PathBuf> {
    let exe = env::current_exe().map_err(|err| err.to_string())?;
    let bin = exe.parent().unwrap_or(Path::new("/"));
    [
        // Installed, or built in a checkout.
        bin.join("../share/sora/quickshell").join(name),
        bin.join("../../examples")
            .join(format!("quickshell-{name}")),
    ]
    .into_iter()
    .find_map(|dir| fs::canonicalize(dir).ok())
    .ok_or_else(|| format!("{name} is not installed; run packaging/install.sh"))
}

fn play(video: &Path) -> Result<()> {
    Command::new("quickshell")
        .arg("-p")
        .arg(quickshell_program("sora-wallpaper-video")?)
        .env(VIDEO, video)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
        .map_err(|err| format!("cannot start quickshell: {err}"))
}

/// Replaces this process with the picker. A second one is not started.
fn pick(options: &Options) -> Result<()> {
    let exe = env::current_exe().map_err(|err| err.to_string())?;
    let picker = quickshell_program("sora-wallpaper")?;
    let err = Command::new("quickshell")
        .args(["--no-duplicate", "-p"])
        .arg(picker)
        .env("SORA_WALLPAPER", exe)
        .env("SORA_BORDER_WIDTH", options.border_width.to_string())
        .env("SORA_BORDER_RADIUS", options.border_radius.to_string())
        .exec();
    Err(format!("cannot start quickshell: {err}"))
}

fn random_number() -> usize {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(0) as usize
}

/// Held until the file is dropped.
fn lock(path: &Path) -> Result<fs::File> {
    let file = fs::File::create(path).map_err(|err| format!("{}: {err}", path.display()))?;
    // SAFETY: flock on a descriptor that is open for the whole call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!(
            "{}: {}",
            path.display(),
            std::io::Error::last_os_error()
        ));
    }
    Ok(file)
}

fn signal(process: i32, signal: i32) {
    // SAFETY: kill has no memory effects; the id came from /proc just now.
    unsafe { libc::kill(process, signal) };
}

/// Processes with this name that show their windows on our compositor. The user
/// may be logged in to other sessions whose programs are none of our business.
/// With `variable` only those that have it in their environment.
fn session_processes(name: &str, variable: Option<&str>) -> Vec<i32> {
    let ours = |variable: &str| {
        let mut entry = format!("{variable}=").into_bytes();
        entry.extend_from_slice(env::var_os(variable)?.as_bytes());
        Some(entry)
    };
    let (Some(display), Some(runtime)) = (ours("WAYLAND_DISPLAY"), ours("XDG_RUNTIME_DIR")) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let process = entry.file_name().to_str()?.parse().ok()?;
            let comm = fs::read(entry.path().join("comm")).ok()?;
            if comm.trim_ascii_end() != name.as_bytes() {
                return None;
            }
            let environment = fs::read(entry.path().join("environ")).ok()?;
            let has = |entry: &[u8]| environment.split(|b| *b == 0).any(|item| item == entry);
            let marked = variable.is_none_or(|variable| {
                environment
                    .split(|b| *b == 0)
                    .any(|item| item.starts_with(format!("{variable}=").as_bytes()))
            });
            (has(&display) && has(&runtime) && marked).then_some(process)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_have_defaults_and_survive_bad_input() {
        let home = Path::new("/home/me");
        let defaults = Options {
            directory: PathBuf::from("/home/me/Pictures/Wallpapers"),
            default: None,
            theme: true,
            on_change: None,
            border_width: 2,
            border_radius: 10,
        };
        for text in [
            "",
            "[broken",
            "wallpaper = 1",
            "[wallpaper]\ntheme = 3\ndirectory = \"\"",
        ] {
            assert_eq!(Options::parse(text, home), defaults, "{text}");
        }
        let options = Options::parse(
            "[wallpaper]\ndirectory = \"/w\"\ndefault = \"~/a.png\"\ntheme = false\non_change = \"x\"\n\
             [appearance]\nborder_radius = 0\nborder_width = 900\n[decoration]\nborder_width = 1",
            home,
        );
        assert_eq!(options.directory, Path::new("/w"));
        assert_eq!(options.default, Some(PathBuf::from("/home/me/a.png")));
        assert!(!options.theme);
        assert_eq!(options.on_change.as_deref(), Some("x"));
        assert_eq!((options.border_width, options.border_radius), (32, 0));
    }
}
