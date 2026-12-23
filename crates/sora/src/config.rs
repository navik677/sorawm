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

use smithay::utils::Transform;
use sora_config::ThemeMode;

use crate::effects::AnimationsConfig;
use crate::layout::{Direction, LayoutMode};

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

/// Upper bound for sizes, gaps and offsets read from the config. Keeps the
/// i64 -> i32 conversion and later geometry arithmetic from overflowing.
const MAX_PIXELS: i64 = 65_535;
/// Lockers to try, best first, when `[lock] command` is not set.
const DEFAULT_LOCKERS: &str = "sora-lock swaylock hyprlock gtklock waylock";
/// Colours that belong to the wallpaper, next to config.toml.
const THEME_FILE: &str = "theme.toml";
/// Upper bound for the workspace count.
const MAX_WORKSPACES: i64 = 256;

/// Shell command for the first installed ext-session-lock client. `dir` is where
/// sora itself is installed; it is not necessarily in `PATH`.
fn default_locker(dir: Option<&Path>) -> String {
    let path = dir
        .and_then(Path::to_str)
        .map(|dir| format!("PATH='{}':\"$PATH\"; ", dir.replace('\'', r"'\''")))
        .unwrap_or_default();
    format!(
        "{path}for l in {DEFAULT_LOCKERS}; do command -v $l >/dev/null && exec $l; done; exit 127"
    )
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
    /// The window switcher, open while the modifier is held.
    SwitcherNext,
    SwitcherPrev,
    /// All workspaces at once.
    Overview,
    ZoomIn,
    ZoomOut,
    ToggleFloating,
    /// Keep the window on the screen on every workspace.
    TogglePin,
    /// `next`, `prev` or a name.
    FocusOutput(String),
    MoveToOutput(String),
    ToggleMaximized,
    ToggleFullscreen,
    ToggleMinimized,
    SwapNext,
    SwapPrev,
    /// Cycle the active workspace through spiral -> master -> grid.
    LayoutNext,
    FocusDirection(Direction),
    SwapDirection(Direction),
    /// Grow/shrink the focused window by (`x`, `y`) logical pixels.
    Resize(i32, i32),
    ToggleSplit,
    TogglePseudo,
    /// Show or hide the special workspace.
    ToggleSpecial,
    MoveToSpecial,
    /// Next/previous occupied workspace.
    WorkspaceNext,
    WorkspacePrev,
    /// Spawn a shell command (config field `command`) as a detached child
    /// pointed at sora's Wayland socket.
    Spawn(String),
    /// Run the `[lock]` command, or restart a locker that died.
    Lock,
    Exit,
}

/// A single key binding.
#[derive(Debug, Clone)]
pub struct Bind {
    pub mods: Vec<Modifier>,
    pub key: u32,
    pub action: Action,
    /// Keep firing while the key is held.
    pub repeat: bool,
    /// `spawn` binds only: also works on the lock screen.
    pub locked: bool,
}

pub use sora_config::binds::{WHEEL_DOWN, WHEEL_UP, key_code};

/// Linear RGBA color parsed from `#rrggbb` or `#rrggbbaa`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let hex = value.trim().strip_prefix('#')?;
        if hex.len() != 6 && hex.len() != 8 {
            return None;
        }
        let parse_byte = |range: std::ops::Range<usize>| -> Option<f32> {
            u8::from_str_radix(hex.get(range)?, 16)
                .ok()
                .map(|byte| byte as f32 / 255.0)
        };
        Some(Self {
            r: parse_byte(0..2)?,
            g: parse_byte(2..4)?,
            b: parse_byte(4..6)?,
            a: if hex.len() == 8 {
                parse_byte(6..8)?
            } else {
                1.0
            },
        })
    }
}

/// Visual appearance settings (new `[appearance]` section). Legacy
/// `[decoration]` keys are mapped into this struct unless overridden.
#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceConfig {
    pub border_width: i32,
    pub border_radius: i32,
    pub active_border_color: Rgba,
    pub inactive_border_color: Rgba,
    /// Global window opacity multiplier (0.0..=1.0), combined with
    /// per-window rule opacity.
    pub opacity: f32,
    pub blur_enabled: bool,
    pub blur_radius: i32,
    pub blur_passes: i32,
    pub gaps_in: i32,
    pub gaps_out: i32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            border_width: 2,
            border_radius: 10,
            active_border_color: Rgba::new(0.3, 0.55, 1.0, 1.0),
            inactive_border_color: Rgba::new(0.25, 0.25, 0.3, 1.0),
            opacity: 1.0,
            blur_enabled: false,
            blur_radius: 12,
            blur_passes: 3,
            gaps_in: 0,
            gaps_out: 0,
        }
    }
}

/// Visual decoration settings (legacy `[decoration]`, kept for backwards
/// compatibility with existing configs).
#[derive(Debug, Clone, PartialEq)]
pub struct DecorationConfig {
    pub border_width: i32,
    pub border_active: Rgba,
    pub border_inactive: Rgba,
    pub background: Rgba,
}

impl Default for DecorationConfig {
    fn default() -> Self {
        Self {
            border_width: 2,
            border_active: Rgba::new(0.3, 0.55, 1.0, 1.0),
            border_inactive: Rgba::new(0.25, 0.25, 0.3, 1.0),
            background: Rgba::new(0.1, 0.1, 0.12, 1.0),
        }
    }
}

/// X keyboard layout / repeat settings.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardConfig {
    pub layout: String,
    pub variant: String,
    pub options: Option<String>,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            layout: "us".to_string(),
            variant: String::new(),
            options: None,
            repeat_rate: 25,
            repeat_delay: 600,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchpadConfig {
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    /// Pointer acceleration multiplier (1.0 = neutral).
    pub accel: f64,
    /// Swipes for workspaces and the overview, and `pinch`.
    pub gestures: bool,
    /// 3 or 4; the other number is left to the programs.
    pub swipe_fingers: u32,
    /// Command for a pinch with three fingers or more.
    pub pinch: String,
}

impl Default for TouchpadConfig {
    fn default() -> Self {
        Self {
            natural_scroll: false,
            tap_to_click: true,
            accel: 1.0,
            gestures: true,
            swipe_fingers: 3,
            pinch: "sora-shell toggle launcher".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MouseConfig {
    pub natural_scroll: bool,
    pub accel: f64,
    /// Modifier held to move/resize floating windows with the mouse.
    pub drag_modifier: Modifier,
    /// Moving the pointer over a window focuses it.
    pub focus_follows_mouse: bool,
}

impl Default for MouseConfig {
    fn default() -> Self {
        Self {
            natural_scroll: false,
            accel: 1.0,
            drag_modifier: Modifier::Alt,
            focus_follows_mouse: true,
        }
    }
}

/// Input device settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputConfig {
    pub keyboard: KeyboardConfig,
    pub touchpad: TouchpadConfig,
    pub mouse: MouseConfig,
    pub touch: TouchConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchConfig {
    pub enabled: bool,
    /// How the touch panel is turned against the picture, for panels that do not
    /// tell libinput. `None`: as the output is.
    pub transform: Option<Transform>,
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            transform: None,
        }
    }
}

/// Per-output configuration. The winit backend exposes a single nested
/// output (`NESTED-0`); `name = "*"` or an empty name matches it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonitorConfig {
    pub name: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// Refresh rate in Hz.
    pub refresh: Option<f64>,
    pub scale: Option<f64>,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

/// A rule applied to new toplevels when its matchers succeed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowRule {
    /// Case-insensitive exact app_id match.
    pub app_id: Option<String>,
    /// Case-insensitive title substring match.
    pub title: Option<String>,
    pub floating: Option<bool>,
    /// On every workspace, if it floats.
    pub pinned: Option<bool>,
    pub workspace: Option<usize>,
    pub opacity: Option<f32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
}

impl WindowRule {
    pub fn matches(&self, app_id: &str, title: &str) -> bool {
        if let Some(pattern) = &self.app_id
            && !app_id.eq_ignore_ascii_case(pattern)
        {
            return false;
        }
        if let Some(pattern) = &self.title
            && !title.to_lowercase().contains(&pattern.to_lowercase())
        {
            return false;
        }
        true
    }
}

/// A rule for layer surfaces: bars, launchers, notifications.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayerRule {
    /// Exact namespace, or its beginning followed by `*`.
    pub namespace: String,
    /// False for programs that move by themselves.
    pub animate: Option<bool>,
}

impl LayerRule {
    pub fn matches(&self, namespace: &str) -> bool {
        match self.namespace.strip_suffix('*') {
            Some(start) => namespace.starts_with(start),
            None => namespace == self.namespace,
        }
    }
}

/// Parsed configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub workspaces: usize,
    /// Gap between tiled windows (and around the tiling zone), in logical
    /// pixels; each window is inset by `gap / 2` on every side. 0 = none.
    pub gap: i32,
    pub input: InputConfig,
    pub monitors: Vec<MonitorConfig>,
    pub decoration: DecorationConfig,
    pub appearance: AppearanceConfig,
    pub animations: AnimationsConfig,
    /// Default tiling algorithm for newly created workspaces.
    pub layout: LayoutMode,
    pub window_rules: Vec<WindowRule>,
    pub layer_rules: Vec<LayerRule>,
    /// Commands executed once at compositor startup.
    pub autostart: Vec<String>,
    /// Stands in for `super` in every bind while sora runs nested, where the
    /// parent compositor keeps Super for itself.
    pub nested_modifier: Option<Modifier>,
    pub idle: crate::idle::IdleConfig,
    pub night: crate::night::NightConfig,
    /// Shell command of the ext-session-lock client (`[lock] command`).
    pub lock_command: String,
    pub binds: Vec<Bind>,
    /// `None`: colours follow the wallpaper, as without this setting.
    pub theme_mode: Option<ThemeMode>,
    /// Everything the colours and the wallpaper depend on, apart from the time.
    pub look: String,
}

impl Config {
    /// Effective inner/outer gaps (`((gaps_in, gaps_out))`).
    pub fn gaps(&self) -> (i32, i32) {
        (
            self.appearance.gaps_in.max(0),
            self.appearance.gaps_out.max(0),
        )
    }

    /// First monitor rule matching `name` (or a wildcard/unnamed rule).
    pub fn monitor_for(&self, name: &str) -> Option<&MonitorConfig> {
        self.monitors
            .iter()
            .find(|m| m.name.is_empty() || m.name == "*" || m.name.eq_ignore_ascii_case(name))
    }

    /// Whether sora animates layer surfaces with this namespace.
    pub fn animates_layer(&self, namespace: &str) -> bool {
        self.layer_rules
            .iter()
            .filter(|rule| rule.matches(namespace))
            .filter_map(|rule| rule.animate)
            .next_back()
            .unwrap_or(true)
    }

    /// All window rules matching the given app_id/title, in config order.
    pub fn matching_rules<'a>(
        &'a self,
        app_id: &str,
        title: &str,
    ) -> impl Iterator<Item = &'a WindowRule> {
        self.window_rules
            .iter()
            .filter(move |rule| rule.matches(app_id, title))
    }
}

/// Last change of the config or its theme, for the config watcher fallback.
impl Config {
    /// For games: every frame belongs to the window, nothing moves or shines
    /// through.
    pub fn without_effects(&mut self) {
        let mut off = toml_edit::Table::new();
        off.insert("enabled", toml_edit::value(false));
        self.animations = AnimationsConfig::parse(&off);
        self.appearance.blur_enabled = false;
        self.appearance.opacity = 1.0;
        for rule in &mut self.window_rules {
            rule.opacity = None;
        }
    }
}

pub fn mtime_of(path: &Path) -> Option<std::time::SystemTime> {
    [
        path,
        &path.with_file_name(sora_config::OVERRIDES),
        &path.with_file_name(THEME_FILE),
    ]
    .into_iter()
    .filter_map(|path| std::fs::metadata(path).ok()?.modified().ok())
    .max()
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
pub fn default_binds() -> Vec<Bind> {
    sora_config::binds::defaults()
        .iter()
        .filter_map(parse_bind)
        .collect()
}

/// Defaults with no binds overridden.
pub fn default_config() -> Config {
    Config {
        workspaces: 4,
        gap: 0,
        input: InputConfig::default(),
        monitors: Vec::new(),
        decoration: DecorationConfig::default(),
        appearance: AppearanceConfig::default(),
        animations: AnimationsConfig::default(),
        layout: LayoutMode::Spiral,
        window_rules: Vec::new(),
        layer_rules: Vec::new(),
        autostart: Vec::new(),
        nested_modifier: None,
        idle: Default::default(),
        night: Default::default(),
        lock_command: default_locker(
            std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(Path::parent),
        ),
        binds: default_binds(),
        theme_mode: None,
        look: String::new(),
    }
}

/// The settings that sora-wallpaper turns into a theme.
fn look_of(doc: &toml_edit::DocumentMut) -> String {
    ["wallpaper", "palette", "preset"]
        .iter()
        .filter_map(|section| doc.get(section))
        .map(sora_config::json)
        .collect()
}

/// Puts the colours of a generated theme over those of the config. Nothing else
/// is taken from it: a colour scheme must not be able to run commands.
fn apply_theme(doc: &mut toml_edit::DocumentMut, theme: &str) {
    let theme = match theme.parse::<toml_edit::DocumentMut>() {
        Ok(theme) => theme,
        Err(err) => {
            tracing::warn!(error = %err, "theme: ignored");
            return;
        }
    };
    for (section, key) in [
        ("appearance", "active_border_color"),
        ("appearance", "inactive_border_color"),
        ("decoration", "background"),
    ] {
        let Some(color) = theme
            .get(section)
            .and_then(|table| table.get(key))
            .and_then(|value| value.as_str())
            .filter(|color| Rgba::parse(color).is_some())
        else {
            continue;
        };
        let table = doc
            .entry(section)
            .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()));
        if let Some(table) = table.as_table_mut() {
            // The older spelling is read later and would win.
            table.remove(match key {
                "active_border_color" => "border_active",
                "inactive_border_color" => "border_inactive",
                _ => "",
            });
            table.insert(key, toml_edit::value(color));
        }
    }
}

/// Parses a TOML config file. Unknown keys are ignored, unknown binds are
/// dropped with a warning so a typo cannot brick the keymap.
pub fn load(path: &Path) -> Result<Config, String> {
    let layers = sora_config::read(path)?;
    if let Some(problem) = &layers.problem {
        tracing::warn!(error = %problem, "config: overrides ignored");
    }
    let mut doc = layers.merged;
    if let Ok(theme) = std::fs::read_to_string(path.with_file_name(THEME_FILE)) {
        apply_theme(&mut doc, &theme);
    }

    let mut config = default_config();
    config.theme_mode = ThemeMode::of(&doc);
    config.look = look_of(&doc);

    if let Some(general) = doc.get("general").and_then(|g| g.as_table()) {
        if let Some(workspaces) = general.get("workspaces").and_then(|w| w.as_integer())
            && workspaces > 0
        {
            config.workspaces = workspaces.min(MAX_WORKSPACES) as usize;
        }
        if let Some(gap) = general.get("gap").and_then(|g| g.as_integer()) {
            config.gap = gap.clamp(0, MAX_PIXELS) as i32;
            config.appearance.gaps_in = config.gap;
        }
        if let Some(name) = general.get("nested_modifier").and_then(|v| v.as_str()) {
            config.nested_modifier = modifier(name);
            if config.nested_modifier.is_none() {
                tracing::warn!(name, "config: unknown nested_modifier");
            }
        }
        if let Some(layout) = general.get("layout").and_then(|v| v.as_str()) {
            match LayoutMode::parse(layout) {
                Some(mode) => config.layout = mode,
                None => tracing::warn!(layout, "config: unknown layout"),
            }
        }
    }

    if let Some(decoration) = doc.get("decoration").and_then(|d| d.as_table()) {
        if let Some(width) = decoration.get("border_width").and_then(|v| v.as_integer()) {
            let width = width.clamp(0, 32) as i32;
            config.decoration.border_width = width;
            config.appearance.border_width = width;
        }
        for (key, field) in [
            ("border_active", &mut config.decoration.border_active),
            ("border_inactive", &mut config.decoration.border_inactive),
            ("background", &mut config.decoration.background),
        ] {
            if let Some(value) = decoration.get(key).and_then(|v| v.as_str()) {
                match Rgba::parse(value) {
                    Some(color) => {
                        *field = color;
                        match key {
                            "border_active" => config.appearance.active_border_color = color,
                            "border_inactive" => config.appearance.inactive_border_color = color,
                            _ => {}
                        }
                    }
                    None => tracing::warn!(key, value, "config: invalid color"),
                }
            }
        }
    }

    if let Some(appearance) = doc.get("appearance").and_then(|a| a.as_table()) {
        if let Some(width) = appearance.get("border_width").and_then(|v| v.as_integer()) {
            config.appearance.border_width = width.clamp(0, 32) as i32;
        }
        if let Some(radius) = appearance.get("border_radius").and_then(|v| v.as_integer()) {
            config.appearance.border_radius = radius.clamp(0, 128) as i32;
        }
        for (keys, field) in [
            (
                ["active_border_color", "border_active"],
                &mut config.appearance.active_border_color,
            ),
            (
                ["inactive_border_color", "border_inactive"],
                &mut config.appearance.inactive_border_color,
            ),
        ] {
            for key in keys {
                if let Some(value) = appearance.get(key).and_then(|v| v.as_str()) {
                    match Rgba::parse(value) {
                        Some(color) => *field = color,
                        None => tracing::warn!(key, value, "config: invalid color"),
                    }
                }
            }
        }
        if let Some(opacity) = appearance.get("opacity").and_then(as_f64) {
            config.appearance.opacity = opacity.clamp(0.0, 1.0) as f32;
        }
        if let Some(enabled) = appearance.get("blur_enabled").and_then(|v| v.as_bool()) {
            config.appearance.blur_enabled = enabled;
        }
        if let Some(radius) = appearance.get("blur_radius").and_then(|v| v.as_integer()) {
            config.appearance.blur_radius = radius.clamp(1, 64) as i32;
        }
        if let Some(passes) = appearance.get("blur_passes").and_then(|v| v.as_integer()) {
            config.appearance.blur_passes = passes.clamp(1, 8) as i32;
        }
        for (key, field) in [
            ("gaps_in", &mut config.appearance.gaps_in),
            ("gaps_out", &mut config.appearance.gaps_out),
        ] {
            if let Some(value) = appearance.get(key).and_then(|v| v.as_integer()) {
                *field = value.clamp(0, MAX_PIXELS) as i32;
            }
        }
    }

    if let Some(animations) = doc.get("animations").and_then(|a| a.as_table_like()) {
        config.animations = AnimationsConfig::parse(animations);
    }

    if let Some(input) = doc.get("input").and_then(|i| i.as_table()) {
        if let Some(keyboard) = input.get("keyboard").and_then(|k| k.as_table()) {
            if let Some(layout) = keyboard.get("layout").and_then(|v| v.as_str()) {
                config.input.keyboard.layout = layout.to_string();
            }
            if let Some(variant) = keyboard.get("variant").and_then(|v| v.as_str()) {
                config.input.keyboard.variant = variant.to_string();
            }
            if let Some(options) = keyboard.get("options").and_then(|v| v.as_str())
                && !options.trim().is_empty()
            {
                config.input.keyboard.options = Some(options.to_string());
            }
            if let Some(rate) = keyboard.get("repeat_rate").and_then(|v| v.as_integer())
                && rate > 0
            {
                config.input.keyboard.repeat_rate = rate as i32;
            }
            if let Some(delay) = keyboard.get("repeat_delay").and_then(|v| v.as_integer())
                && delay >= 0
            {
                config.input.keyboard.repeat_delay = delay as i32;
            }
        }
        if let Some(touchpad) = input.get("touchpad").and_then(|t| t.as_table()) {
            if let Some(natural) = touchpad.get("natural_scroll").and_then(|v| v.as_bool()) {
                config.input.touchpad.natural_scroll = natural;
            }
            if let Some(on) = touchpad.get("gestures").and_then(|v| v.as_bool()) {
                config.input.touchpad.gestures = on;
            }
            if let Some(fingers) = touchpad.get("swipe_fingers").and_then(|v| v.as_integer()) {
                config.input.touchpad.swipe_fingers = fingers.clamp(3, 4) as u32;
            }
            if let Some(command) = touchpad.get("pinch").and_then(|v| v.as_str()) {
                config.input.touchpad.pinch = command.to_string();
            }
            if let Some(tap) = touchpad.get("tap_to_click").and_then(|v| v.as_bool()) {
                config.input.touchpad.tap_to_click = tap;
            }
            if let Some(accel) = touchpad.get("accel").and_then(as_f64)
                && accel >= 0.0
            {
                config.input.touchpad.accel = accel;
            }
        }
        if let Some(touch) = input.get("touch") {
            if let Some(enabled) = touch.get("enabled").and_then(|v| v.as_bool()) {
                config.input.touch.enabled = enabled;
            }
            if let Some(name) = touch.get("transform").and_then(|v| v.as_str()) {
                config.input.touch.transform = transform(name);
                if config.input.touch.transform.is_none() {
                    tracing::warn!(name, "config: unknown touch transform");
                }
            }
        }
        if let Some(mouse) = input.get("mouse").and_then(|m| m.as_table()) {
            if let Some(natural) = mouse.get("natural_scroll").and_then(|v| v.as_bool()) {
                config.input.mouse.natural_scroll = natural;
            }
            if let Some(accel) = mouse.get("accel").and_then(as_f64)
                && accel >= 0.0
            {
                config.input.mouse.accel = accel;
            }
            if let Some(value) = mouse.get("focus_follows_mouse").and_then(|v| v.as_bool()) {
                config.input.mouse.focus_follows_mouse = value;
            }
            if let Some(name) = mouse.get("drag_modifier").and_then(|v| v.as_str()) {
                match modifier(name) {
                    Some(value) => config.input.mouse.drag_modifier = value,
                    None => tracing::warn!(name, "config: unknown drag_modifier"),
                }
            }
        }
        // Convenience aliases at the [input] level.
        if let Some(layout) = input.get("xkb_layout").and_then(|v| v.as_str()) {
            config.input.keyboard.layout = layout.to_string();
        }
        if let Some(variant) = input.get("xkb_variant").and_then(|v| v.as_str()) {
            config.input.keyboard.variant = variant.to_string();
        }
        if let Some(options) = input.get("xkb_options").and_then(|v| v.as_str())
            && !options.trim().is_empty()
        {
            config.input.keyboard.options = Some(options.to_string());
        }
    }

    if let Some(monitors) = doc.get("monitor").and_then(|m| m.as_array_of_tables()) {
        for table in monitors.iter() {
            config.monitors.push(parse_monitor(table));
        }
    } else if let Some(table) = doc.get("monitor").and_then(|m| m.as_table()) {
        config.monitors.push(parse_monitor(table));
    }

    if let Some(rules) = doc.get("window_rule").and_then(|r| r.as_array_of_tables()) {
        for table in rules.iter() {
            if let Some(rule) = parse_window_rule(table) {
                config.window_rules.push(rule);
            }
        }
    } else if let Some(table) = doc.get("window_rule").and_then(|r| r.as_table())
        && let Some(rule) = parse_window_rule(table)
    {
        config.window_rules.push(rule);
    }

    if let Some(rules) = doc.get("layer_rule").and_then(|r| r.as_array_of_tables()) {
        config
            .layer_rules
            .extend(rules.iter().filter_map(parse_layer_rule));
    } else if let Some(table) = doc.get("layer_rule").and_then(|r| r.as_table()) {
        config.layer_rules.extend(parse_layer_rule(table));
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
    if let Some(commands) = doc.get("exec-once").and_then(|v| v.as_array()) {
        for command in commands.iter().filter_map(|v| v.as_str()) {
            if !command.trim().is_empty() {
                config.autostart.push(command.to_string());
            }
        }
    }

    if let Some(night) = doc.get("night_light").and_then(|n| n.as_table_like()) {
        config.night = crate::night::NightConfig::parse(night);
    }
    if let Some(idle) = doc.get("idle").and_then(|i| i.as_table_like()) {
        config.idle = crate::idle::IdleConfig::parse(idle);
    }

    if let Some(command) = doc
        .get("lock")
        .and_then(|lock| lock.get("command"))
        .and_then(|v| v.as_str())
    {
        config.lock_command = command.to_string();
    }

    if let Some(items) = doc.get("bind").and_then(|b| b.as_array_of_tables()) {
        config.binds = items.iter().filter_map(parse_bind).collect();
    }

    Ok(config)
}

/// Unknown binds are dropped with a warning.
fn parse_bind(table: &toml_edit::Table) -> Option<Bind> {
    let keys = table.get("keys").and_then(|k| k.as_str()).unwrap_or("alt");
    let key_name = table.get("key").and_then(|k| k.as_str()).unwrap_or("");
    let action = table.get("action").and_then(|a| a.as_str()).unwrap_or("");
    let arg = table.get("arg").and_then(|a| a.as_integer()).unwrap_or(0);
    let command = table
        .get("command")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();

    let flag = |name| table.get(name).and_then(|v| v.as_bool()).unwrap_or(false);
    let pixels = |name| {
        let value = table.get(name).and_then(|v| v.as_integer()).unwrap_or(0);
        value.clamp(-10_000, 10_000) as i32
    };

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
        return None;
    }
    let Some(code) = key_code(key_name) else {
        tracing::warn!(key = key_name, "config: unknown key name");
        return None;
    };
    let output = || {
        let name = table.get("output").and_then(|name| name.as_str());
        name.unwrap_or("next").to_string()
    };
    let action = match action {
        "close" => Action::Close,
        "togglefloating" => Action::ToggleFloating,
        "togglepin" => Action::TogglePin,
        "togglemaximized" => Action::ToggleMaximized,
        "togglefullscreen" => Action::ToggleFullscreen,
        "toggleminimized" => Action::ToggleMinimized,
        "swapnext" => Action::SwapNext,
        "swapprev" => Action::SwapPrev,
        "layoutnext" => Action::LayoutNext,
        "spawn" => {
            if command.is_empty() {
                tracing::warn!("config: spawn bind without command");
                return None;
            }
            Action::Spawn(command)
        }
        "lock" => Action::Lock,
        "focusleft" => Action::FocusDirection(Direction::Left),
        "focusright" => Action::FocusDirection(Direction::Right),
        "focusup" => Action::FocusDirection(Direction::Up),
        "focusdown" => Action::FocusDirection(Direction::Down),
        "swapleft" => Action::SwapDirection(Direction::Left),
        "swapright" => Action::SwapDirection(Direction::Right),
        "swapup" => Action::SwapDirection(Direction::Up),
        "swapdown" => Action::SwapDirection(Direction::Down),
        "resize" => Action::Resize(pixels("x"), pixels("y")),
        "togglesplit" => Action::ToggleSplit,
        "togglepseudo" => Action::TogglePseudo,
        "togglespecial" => Action::ToggleSpecial,
        "movetospecial" => Action::MoveToSpecial,
        "workspacenext" => Action::WorkspaceNext,
        "workspaceprev" => Action::WorkspacePrev,
        "exit" => Action::Exit,
        "overview" => Action::Overview,
        "zoomin" => Action::ZoomIn,
        "zoomout" => Action::ZoomOut,
        "switchernext" => Action::SwitcherNext,
        "switcherprev" => Action::SwitcherPrev,
        "focusnext" => Action::FocusNext,
        "focusprev" => Action::FocusPrev,
        "focusoutput" => Action::FocusOutput(output()),
        "movetooutput" => Action::MoveToOutput(output()),
        "workspace" | "tag" => Action::Workspace(arg.max(0) as usize),
        "movetoworkspace" | "movetotag" => Action::MoveToWorkspace(arg.max(0) as usize),
        _ => {
            tracing::warn!(action, "config: unknown action");
            return None;
        }
    };
    Some(Bind {
        mods,
        key: code,
        action,
        repeat: flag("repeat"),
        locked: flag("locked"),
    })
}

/// Names as in wl_output and wlr-randr.
fn transform(name: &str) -> Option<Transform> {
    Some(match name {
        "normal" => Transform::Normal,
        "90" => Transform::_90,
        "180" => Transform::_180,
        "270" => Transform::_270,
        "flipped" => Transform::Flipped,
        "flipped-90" => Transform::Flipped90,
        "flipped-180" => Transform::Flipped180,
        "flipped-270" => Transform::Flipped270,
        _ => return None,
    })
}

fn as_f64(value: &toml_edit::Item) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|v| v as f64))
        // TOML allows `inf` and `nan`; neither is a usable setting.
        .filter(|v| v.is_finite())
}

fn parse_monitor(table: &toml_edit::Table) -> MonitorConfig {
    let int = |key: &str| {
        table
            .get(key)
            .and_then(|v| v.as_integer())
            .filter(|v| *v > 0)
            .map(|v| v.min(MAX_PIXELS) as i32)
    };
    let signed = |key: &str| {
        table
            .get(key)
            .and_then(|v| v.as_integer())
            .map(|v| v.clamp(-MAX_PIXELS, MAX_PIXELS) as i32)
    };
    MonitorConfig {
        name: table
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("*")
            .to_string(),
        width: int("width"),
        height: int("height"),
        refresh: table.get("refresh").and_then(as_f64).filter(|v| *v > 0.0),
        scale: table
            .get("scale")
            .and_then(as_f64)
            .filter(|v| *v > 0.0)
            .map(|v| v.clamp(0.25, 10.0)),
        x: signed("x"),
        y: signed("y"),
    }
}

fn parse_window_rule(table: &toml_edit::Table) -> Option<WindowRule> {
    let string = |key: &str| {
        table
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .filter(|s| !s.is_empty())
    };
    let rule = WindowRule {
        app_id: string("app_id"),
        title: string("title"),
        floating: table.get("floating").and_then(|v| v.as_bool()),
        pinned: table.get("pinned").and_then(|v| v.as_bool()),
        workspace: table
            .get("workspace")
            .and_then(|v| v.as_integer())
            .filter(|v| *v >= 0)
            .map(|v| v as usize),
        opacity: table
            .get("opacity")
            .and_then(as_f64)
            .map(|v| v.clamp(0.0, 1.0) as f32),
        width: table
            .get("width")
            .and_then(|v| v.as_integer())
            .filter(|v| *v > 0)
            .map(|v| v.min(MAX_PIXELS) as i32),
        height: table
            .get("height")
            .and_then(|v| v.as_integer())
            .filter(|v| *v > 0)
            .map(|v| v.min(MAX_PIXELS) as i32),
    };
    if rule == WindowRule::default() {
        tracing::warn!("config: empty window_rule ignored");
        return None;
    }
    Some(rule)
}

fn parse_layer_rule(table: &toml_edit::Table) -> Option<LayerRule> {
    let namespace = table.get("namespace").and_then(|v| v.as_str());
    let Some(namespace) = namespace.filter(|s| !s.is_empty()) else {
        tracing::warn!("config: layer_rule without a namespace ignored");
        return None;
    };
    Some(LayerRule {
        namespace: namespace.to_string(),
        animate: table.get("animate").and_then(|v| v.as_bool()),
    })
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
    fn games_get_a_picture_without_effects() {
        let mut config = default_config();
        config.appearance.blur_enabled = true;
        config.appearance.opacity = 0.8;
        config.without_effects();
        assert!(!config.animations.window_open.enabled && !config.animations.workspace.enabled);
        assert!(!config.appearance.blur_enabled && config.appearance.opacity == 1.0);
    }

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
                    && matches!(&b.action, Action::Spawn(cmd) if cmd.contains("kitty")))
        );
    }

    #[test]
    fn touch_settings_and_overrides_are_read() {
        let dir = std::env::temp_dir().join(format!("sora-config-touch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[input.touch]\ntransform = \"270\"\n").unwrap();
        let over = "[input.touch]\nenabled = false\n[[bind]]\nkeys = \"alt\"\nkey = \"q\"\naction = \"none\"";
        std::fs::write(dir.join("overrides.toml"), over).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(config.input.touch.transform, Some(Transform::_270));
        assert!(!config.input.touch.enabled);
        // The shipped binds stay, without the one that was taken away.
        assert_eq!(config.binds.len(), default_binds().len() - 1);
        assert!(!config.binds.iter().any(|bind| bind.action == Action::Close));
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
    fn parses_appearance_section() {
        let toml = r##"
            [appearance]
            border_width = 1
            border_radius = 14
            active_border_color = "#fabd2fcc"
            inactive_border_color = "#3c3836"
            opacity = 0.82
            blur_enabled = true
            blur_radius = 18
            blur_passes = 4
            gaps_in = 8
            gaps_out = 14
        "##;
        let path = std::env::temp_dir().join("sora-config-appearance-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        let a = &config.appearance;
        assert_eq!(a.border_width, 1);
        assert_eq!(a.border_radius, 14);
        assert!((a.active_border_color.r - 250.0 / 255.0).abs() < 0.01);
        assert!((a.active_border_color.a - 204.0 / 255.0).abs() < 0.01);
        assert!((a.opacity - 0.82).abs() < 0.001);
        assert!(a.blur_enabled);
        assert_eq!(a.blur_radius, 18);
        assert_eq!(a.blur_passes, 4);
        assert_eq!(config.gaps(), (8, 14));
    }

    #[test]
    fn parses_layout_setting_and_action() {
        let toml = r#"
            [general]
            layout = "master"

            [[bind]]
            keys = "alt"
            key = "r"
            action = "layoutnext"
        "#;
        let path = std::env::temp_dir().join("sora-config-layout-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.layout, LayoutMode::Master);
        assert_eq!(config.binds.len(), 1);
        assert_eq!(config.binds[0].action, Action::LayoutNext);
        // Unknown layout names are ignored, keeping the default.
        let toml = "[general]\nlayout = \"bogus\"\n";
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.layout, LayoutMode::Spiral);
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
    fn default_locker_prefers_the_one_next_to_sora() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sora it's a test {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let locker = dir.join("sora-lock");
        std::fs::write(&locker, "#!/bin/sh\necho built-in\n").unwrap();
        std::fs::set_permissions(&locker, std::fs::Permissions::from_mode(0o755)).unwrap();
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(default_locker(Some(&dir)))
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(output.stdout, b"built-in\n");
    }

    #[test]
    fn lock_command_replaces_or_disables_the_locker() {
        let path = std::env::temp_dir().join(format!("sora-lock-config-{}", std::process::id()));
        let command = |text: &str| {
            std::fs::write(&path, text).unwrap();
            load(&path).unwrap().lock_command
        };
        assert_eq!(
            command("[lock]\nshow_date = false"),
            default_config().lock_command
        );
        assert!(default_config().lock_command.contains("sora-lock"));
        assert_eq!(command("[lock]\ncommand = \"swaylock\""), "swaylock");
        assert_eq!(command("[lock]\ncommand = \"\""), "");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn theme_replaces_colours_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("sora-theme-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        write(
            "config.toml",
            "[appearance]\nborder_active = \"#111111\"\ninactive_border_color = \"#222222\"\n\
             border_radius = 7\n[lock]\ncommand = \"mine\"",
        );
        let plain = load(&path).unwrap();
        write(
            "theme.toml",
            "[appearance]\nactive_border_color = \"#aabbcc\"\ninactive_border_color = \"bad\"\n\
             border_radius = 0\n[decoration]\nbackground = \"#010203\"\n\
             [lock]\ncommand = \"evil\"\n[autostart]\nexec-once = [\"evil\"]",
        );
        let themed = load(&path).unwrap();
        assert_eq!(
            themed.appearance.active_border_color,
            Rgba::parse("#aabbcc").unwrap()
        );
        assert_eq!(
            themed.appearance.inactive_border_color,
            plain.appearance.inactive_border_color
        );
        assert_eq!(
            themed.decoration.background,
            Rgba::parse("#010203").unwrap()
        );
        assert_eq!(themed.appearance.border_radius, 7);
        assert_eq!(themed.lock_command, "mine");
        assert!(themed.autostart.is_empty());

        write("theme.toml", "[broken");
        assert_eq!(
            load(&path).unwrap().appearance.active_border_color,
            plain.appearance.active_border_color
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn example_config_parses() {
        let path = std::env::temp_dir().join("sora-example-config-test.toml");
        std::fs::write(&path, include_str!("../../../config.example.toml")).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.workspaces, 5);
        assert_eq!(config.gap, 6);
        assert_eq!(config.monitors.len(), 1);
        let animations = &config.animations;
        assert!(animations.layer_open.enabled && !animations.pulse.enabled);
        assert_ne!(
            animations.window_open,
            AnimationsConfig::default().window_open
        );
        assert_eq!(config.window_rules.len(), 3);
        assert_eq!(config.autostart.len(), 4);
        assert!(!config.binds.is_empty());
        assert!(!config.window_rules.is_empty());
    }

    #[test]
    fn gruvbox_example_config_parses() {
        let path = std::env::temp_dir().join("sora-gruvbox-config-test.toml");
        std::fs::write(&path, include_str!("../../../examples/config.gruvbox.toml")).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.workspaces, 5);
        assert_eq!(config.layout, LayoutMode::Spiral);
        assert_eq!(config.appearance.border_radius, 12);
        assert_eq!(config.appearance.border_width, 2);
        assert!((config.appearance.active_border_color.r - 250.0 / 255.0).abs() < 0.01);
        assert!(config.appearance.blur_enabled);
        assert_eq!(config.gaps(), (8, 12));
        assert!(config.binds.iter().any(|b| b.action == Action::LayoutNext));
        assert!(!config.autostart.is_empty());
    }

    #[test]
    fn parses_colors() {
        let c = Rgba::parse("#ff8000").unwrap();
        assert!((c.r - 1.0).abs() < 0.01);
        assert!((c.g - 0.502).abs() < 0.01);
        assert_eq!(c.b, 0.0);
        assert_eq!(c.a, 1.0);
        let c = Rgba::parse("#00000080").unwrap();
        assert!((c.a - 0.502).abs() < 0.01);
        assert!(Rgba::parse("nope").is_none());
        assert!(Rgba::parse("#12345").is_none());
    }

    #[test]
    fn parses_full_daily_driver_config() {
        let toml = r##"
            [general]
            workspaces = 5
            gap = 8

            [decoration]
            border_width = 3
            border_active = "#ff0000"
            border_inactive = "#00ff00"
            background = "#112233"

            [input.keyboard]
            layout = "us,ua"
            variant = ",winkeys"
            options = "grp:alt_shift_toggle"
            repeat_rate = 40
            repeat_delay = 300

            [input.touchpad]
            natural_scroll = true
            tap_to_click = false
            accel = 0.5

            [input.mouse]
            natural_scroll = true
            accel = 1.5

            [[monitor]]
            name = "*"
            width = 1600
            height = 900
            refresh = 75
            scale = 1.25
            x = 10
            y = 20

            [[window_rule]]
            app_id = "kitty"
            floating = true
            opacity = 0.9
            width = 900
            height = 600

            [[window_rule]]
            app_id = "foot"
            title = "scratch"
            workspace = 2

            [[layer_rule]]
            namespace = "shell-*"
            animate = false

            [[layer_rule]]
            namespace = "shell-bar"
            animate = true

            [[layer_rule]]
            animate = false

            [autostart]
            exec-once = ["quickshell -c sora", "swaybg -i wall.png"]
        "##;
        let path = std::env::temp_dir().join("sora-config-full-test.toml");
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.workspaces, 5);
        assert_eq!(config.gap, 8);
        assert_eq!(config.decoration.border_width, 3);
        assert_eq!(
            config.decoration.border_active,
            Rgba::new(1.0, 0.0, 0.0, 1.0)
        );
        assert_eq!(config.input.keyboard.layout, "us,ua");
        assert_eq!(config.input.keyboard.variant, ",winkeys");
        assert_eq!(
            config.input.keyboard.options.as_deref(),
            Some("grp:alt_shift_toggle")
        );
        assert_eq!(config.input.keyboard.repeat_rate, 40);
        assert_eq!(config.input.keyboard.repeat_delay, 300);
        assert!(config.input.touchpad.natural_scroll);
        assert!(!config.input.touchpad.tap_to_click);
        assert_eq!(config.input.mouse.accel, 1.5);
        let monitor = config.monitor_for("NESTED-0").unwrap();
        assert_eq!(monitor.width, Some(1600));
        assert_eq!(monitor.height, Some(900));
        assert_eq!(monitor.refresh, Some(75.0));
        assert_eq!(monitor.scale, Some(1.25));
        assert_eq!((monitor.x, monitor.y), (Some(10), Some(20)));
        assert_eq!(config.window_rules.len(), 2);
        let kitty = &config.window_rules[0];
        assert!(kitty.matches("kitty", "anything"));
        assert!(!kitty.matches("foot", "kitty"));
        assert_eq!(kitty.floating, Some(true));
        assert_eq!(kitty.opacity, Some(0.9));
        assert_eq!((kitty.width, kitty.height), (Some(900), Some(600)));
        let foot = &config.window_rules[1];
        assert!(foot.matches("foot", "my scratch terminal"));
        assert!(!foot.matches("foot", "other"));
        assert_eq!(foot.workspace, Some(2));
        // Later rules win; one without a namespace is ignored.
        assert_eq!(config.layer_rules.len(), 2);
        assert!(!config.animates_layer("shell-menu"));
        assert!(config.animates_layer("shell-bar"));
        assert!(config.animates_layer("shell"));
        assert!(config.animates_layer("fuzzel"));
        assert_eq!(
            config.autostart,
            vec!["quickshell -c sora", "swaybg -i wall.png"]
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

    #[test]
    fn extreme_numbers_are_clamped() {
        let toml = r#"
            [general]
            workspaces = 9000000000000
            gap = 5000000000
            [appearance]
            opacity = nan
            gaps_out = 5000000000
            [[monitor]]
            scale = inf
            width = 5000000000
            [[monitor]]
            scale = 0.0001
        "#;
        let path =
            std::env::temp_dir().join(format!("sora-config-extreme-{}.toml", std::process::id()));
        std::fs::write(&path, toml).unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.workspaces, MAX_WORKSPACES as usize);
        assert_eq!(config.gaps(), (MAX_PIXELS as i32, MAX_PIXELS as i32));
        assert_eq!(config.appearance.opacity, 1.0);
        assert_eq!(config.monitors[0].scale, None);
        assert_eq!(config.monitors[0].width, Some(MAX_PIXELS as i32));
        assert_eq!(config.monitors[1].scale, Some(0.25));
    }

    #[test]
    fn parses_extended_binds() {
        let path = std::env::temp_dir().join("sora-extended-binds-test.toml");
        std::fs::write(
            &path,
            r#"
            [general]
            nested_modifier = "alt"
            [input.mouse]
            drag_modifier = "super"
            focus_follows_mouse = false
            [[bind]]
            keys = "super ctrl"
            key = "left"
            action = "resize"
            x = -40
            repeat = true
            [[bind]]
            keys = ""
            key = "volumeup"
            action = "spawn"
            command = "true"
            locked = true
            [[bind]]
            keys = "super"
            key = "wheeldown"
            action = "workspacenext"
            "#,
        )
        .unwrap();
        let config = load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(config.nested_modifier, Some(Modifier::Alt));
        assert_eq!(config.input.mouse.drag_modifier, Modifier::Super);
        assert!(!config.input.mouse.focus_follows_mouse);
        assert!(default_config().input.mouse.focus_follows_mouse);
        assert_eq!(config.binds[0].action, Action::Resize(-40, 0));
        assert!(config.binds[0].repeat && !config.binds[0].locked);
        assert!(config.binds[1].locked);
        assert_eq!(config.binds[2].key, WHEEL_DOWN);
    }
}
