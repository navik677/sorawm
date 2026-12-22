//! What moves and how: the `[animations]` settings and the pure geometry of
//! the animation styles. `anim.rs` runs them, `render.rs` draws them.

use smithay::utils::{Physical, Rectangle, Size};
use toml_edit::{Item, TableLike};

/// Shape of a movement over time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Spring {
        /// Squared angular frequency; `None` = whatever suits the event.
        stiffness: Option<f64>,
        /// Damping ratio: 1 never overshoots, lower values bounce.
        damping: f64,
    },
    /// Control points of a CSS-like cubic bezier.
    Bezier([f64; 4]),
}

impl Curve {
    const SMOOTH: Self = Self::Spring {
        stiffness: None,
        damping: 1.0,
    };

    fn preset(name: &str) -> Option<Self> {
        let spring = |damping| Self::Spring {
            stiffness: None,
            damping,
        };
        Some(match name {
            "smooth" => Self::SMOOTH,
            // Slow enough to follow with the eyes.
            "soft" => Self::Spring {
                stiffness: Some(150.0),
                damping: 1.0,
            },
            "gentle" => spring(0.8),
            "bouncy" => spring(0.5),
            "snappy" => Self::Spring {
                stiffness: Some(900.0),
                damping: 1.0,
            },
            "linear" => Self::Bezier([0.0, 0.0, 1.0, 1.0]),
            "ease" => Self::Bezier([0.25, 0.1, 0.25, 1.0]),
            "ease-in" => Self::Bezier([0.42, 0.0, 1.0, 1.0]),
            "ease-out" => Self::Bezier([0.0, 0.0, 0.58, 1.0]),
            "ease-in-out" => Self::Bezier([0.42, 0.0, 0.58, 1.0]),
            "expo-out" => Self::Bezier([0.16, 1.0, 0.3, 1.0]),
            "overshoot" => Self::Bezier([0.05, 0.9, 0.1, 1.1]),
            _ => return None,
        })
    }

    /// An entry of `[animations.curves]`: `[x1, y1, x2, y2]` or
    /// `{ stiffness = .., damping = .. }`.
    fn parse(item: &Item) -> Option<Self> {
        if let Some(points) = item.as_array() {
            let mut out = [0.0; 4];
            if points.len() != 4 {
                return None;
            }
            for (index, (slot, point)) in out.iter_mut().zip(points.iter()).enumerate() {
                let value = point
                    .as_float()
                    .or_else(|| point.as_integer().map(|value| value as f64))
                    .filter(|value| value.is_finite())?;
                // Time must not run backwards.
                *slot = if index % 2 == 0 {
                    value.clamp(0.0, 1.0)
                } else {
                    value.clamp(-2.0, 3.0)
                };
            }
            return Some(Self::Bezier(out));
        }
        let table = item.as_table_like()?;
        Some(Self::Spring {
            stiffness: number(table, "stiffness").map(|value| value.clamp(10.0, 5000.0)),
            damping: number(table, "damping").map_or(1.0, |value| value.clamp(0.2, 1.0)),
        })
    }
}

/// Progress of a bezier at the time fraction `t`.
pub fn bezier([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    let at = |a: f64, b: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if at(x1, x2, middle) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    at(y1, y2, (low + high) / 2.0)
}

/// A curve with its speed, ready to run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Timing {
    Spring { omega: f64, damping: f64 },
    Bezier { points: [f64; 4], seconds: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The nearest screen edge.
    Auto,
    Top,
    Bottom,
    Left,
    Right,
}

/// How a window or a layer surface appears and disappears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    None,
    Fade,
    Zoom,
    Popin,
    Slide,
    Drop,
    Squash,
}

impl Style {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "none" => Self::None,
            "fade" => Self::Fade,
            "zoom" => Self::Zoom,
            "popin" => Self::Popin,
            "slide" => Self::Slide,
            "drop" => Self::Drop,
            "squash" => Self::Squash,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceStyle {
    None,
    Slide,
    SlideVert,
    Fade,
    SlideFade,
    Zoom,
    Stack,
}

impl WorkspaceStyle {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "none" => Self::None,
            "slide" => Self::Slide,
            "slidevert" => Self::SlideVert,
            "fade" => Self::Fade,
            "slidefade" => Self::SlideFade,
            "zoom" => Self::Zoom,
            "stack" => Self::Stack,
            _ => return None,
        })
    }
}

/// Settings of one animated event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation {
    pub enabled: bool,
    pub style: Style,
    pub side: Side,
    /// Size at which zoom and popin start, as a fraction.
    pub scale: Option<f64>,
    /// How strong pulse and dim are.
    pub strength: f64,
    curve: Curve,
    /// Default angular frequency: a spring covers 99% of its way in about
    /// 6.6 / omega seconds.
    omega: f64,
    /// Length of a bezier animation in milliseconds.
    duration: f64,
    speed: f64,
}

impl Animation {
    const fn new(enabled: bool, style: Style, omega: f64) -> Self {
        Self {
            enabled,
            style,
            side: Side::Auto,
            scale: None,
            strength: 0.0,
            curve: Curve::SMOOTH,
            omega,
            duration: 250.0,
            speed: 1.0,
        }
    }

    const fn strength(mut self, strength: f64) -> Self {
        self.strength = strength;
        self
    }

    pub fn timing(&self) -> Timing {
        match self.curve {
            Curve::Spring { stiffness, damping } => Timing::Spring {
                omega: stiffness.map_or(self.omega, f64::sqrt) * self.speed,
                damping,
            },
            Curve::Bezier(points) => Timing::Bezier {
                points,
                seconds: self.duration / 1000.0 / self.speed,
            },
        }
    }

    /// The picture of a surface at `rect` that is `progress` visible
    /// (0 = gone, 1 = in place; springs may overshoot).
    pub fn pose(
        &self,
        progress: f64,
        rect: Rectangle<i32, Physical>,
        output: Size<i32, Physical>,
    ) -> Pose {
        let progress = progress.max(0.0);
        if progress == 1.0 {
            return Pose::IDENTITY;
        }
        let missing = 1.0 - progress;
        let alpha = progress.min(1.0);
        let quick = (progress * 2.0).min(1.0);
        let around_center = |alpha, w, h| Pose {
            alpha,
            map: Affine::scaled((w, h), center(rect)),
        };
        let zoomed = |alpha, from: f64| {
            let scale = from + (1.0 - from) * progress;
            around_center(alpha, scale, scale)
        };
        let shifted = |alpha, x: f64, y: f64| Pose {
            alpha,
            map: Affine::shifted(x * missing, y * missing),
        };
        match self.style {
            Style::None => Pose::IDENTITY,
            Style::Fade => zoomed(alpha, 1.0),
            Style::Zoom => zoomed(alpha, self.scale.unwrap_or(0.9)),
            Style::Popin => zoomed(quick, self.scale.unwrap_or(0.75)),
            Style::Squash => around_center(quick, 1.0 + 0.12 * missing, 0.08 + 0.92 * progress),
            Style::Drop => shifted(quick, 0.0, -0.15 * output.h as f64),
            Style::Slide => {
                let far = rect.loc + rect.size;
                match self.side.resolve(rect, output) {
                    Side::Top => shifted(quick, 0.0, -far.y as f64),
                    Side::Bottom => shifted(quick, 0.0, (output.h - rect.loc.y) as f64),
                    Side::Left => shifted(quick, -far.x as f64, 0.0),
                    Side::Right => shifted(quick, (output.w - rect.loc.x) as f64, 0.0),
                    // Covers the whole output: there is no edge to come from.
                    Side::Auto => zoomed(alpha, 1.0),
                }
            }
        }
    }
}

impl Side {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "auto" => Self::Auto,
            "top" => Self::Top,
            "bottom" => Self::Bottom,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }

    /// The edge `Auto` stands for. A bar that spans the output belongs to the
    /// edge along its long side.
    fn resolve(self, rect: Rectangle<i32, Physical>, output: Size<i32, Physical>) -> Self {
        if self != Self::Auto {
            return self;
        }
        let far = rect.loc + rect.size;
        let mut edges = Vec::new();
        if rect.size.w < output.w {
            edges.push((output.w - far.x, Self::Right));
            edges.push((rect.loc.x, Self::Left));
        }
        if rect.size.h < output.h {
            edges.push((output.h - far.y, Self::Bottom));
            edges.push((rect.loc.y, Self::Top));
        }
        edges
            .into_iter()
            .min_by_key(|(distance, _)| *distance)
            .map_or(Self::Auto, |(_, side)| side)
    }
}

/// A scale followed by a shift, both per axis, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    scale: (f64, f64),
    shift: (f64, f64),
}

impl Affine {
    pub const IDENTITY: Self = Self {
        scale: (1.0, 1.0),
        shift: (0.0, 0.0),
    };

    pub fn shifted(x: f64, y: f64) -> Self {
        Self {
            shift: (x, y),
            ..Self::IDENTITY
        }
    }

    pub fn scaled(scale: (f64, f64), center: (f64, f64)) -> Self {
        Self {
            scale,
            shift: (center.0 * (1.0 - scale.0), center.1 * (1.0 - scale.1)),
        }
    }

    /// `self` first, then `outer`.
    pub fn then(self, outer: Self) -> Self {
        Self {
            scale: (self.scale.0 * outer.scale.0, self.scale.1 * outer.scale.1),
            shift: (
                self.shift.0 * outer.scale.0 + outer.shift.0,
                self.shift.1 * outer.scale.1 + outer.shift.1,
            ),
        }
    }

    /// Edges are rounded, not sizes, so adjacent surfaces stay adjacent.
    pub fn rect(&self, rect: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        if *self == Self::IDENTITY {
            return rect;
        }
        // `floor(x + 0.5)` rounds the same way on both sides of zero, so a
        // plain shift never changes a size.
        let map = |value: i32, scale: f64, shift: f64| {
            (value as f64 * scale + shift + 0.5).floor() as i32
        };
        let x = |value| map(value, self.scale.0, self.shift.0);
        let y = |value| map(value, self.scale.1, self.shift.1);
        let far = rect.loc + rect.size;
        Rectangle::from_extremities((x(rect.loc.x), y(rect.loc.y)), (x(far.x), y(far.y)))
    }
}

pub fn center(rect: Rectangle<i32, Physical>) -> (f64, f64) {
    (
        rect.loc.x as f64 + rect.size.w as f64 / 2.0,
        rect.loc.y as f64 + rect.size.h as f64 / 2.0,
    )
}

/// How a surface looks at one moment of an animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub alpha: f64,
    pub map: Affine,
}

impl Pose {
    pub const IDENTITY: Self = Self {
        alpha: 1.0,
        map: Affine::IDENTITY,
    };
}

/// Pose of a whole workspace `progress` into a switch. `dir` is +1 towards
/// higher indices.
pub fn workspace_pose(
    style: WorkspaceStyle,
    progress: f64,
    incoming: bool,
    dir: f64,
    output: Size<i32, Physical>,
) -> Pose {
    let (w, h) = (output.w as f64, output.h as f64);
    // Way still to go for the incoming workspace, way gone for the outgoing.
    let offset = if incoming {
        (1.0 - progress) * dir
    } else {
        -progress * dir
    };
    let alpha = if incoming { progress } else { 1.0 - progress }.clamp(0.0, 1.0);
    let shifted = |alpha, x: f64, y: f64| Pose {
        alpha,
        map: Affine::shifted(x.round(), y.round()),
    };
    let zoomed = |alpha, scale| Pose {
        alpha,
        map: Affine::scaled((scale, scale), (w / 2.0, h / 2.0)),
    };
    match style {
        WorkspaceStyle::None => shifted(if incoming { 1.0 } else { 0.0 }, 0.0, 0.0),
        WorkspaceStyle::Slide => shifted(1.0, offset * w, 0.0),
        WorkspaceStyle::SlideVert => shifted(1.0, 0.0, offset * h),
        WorkspaceStyle::Fade => shifted(alpha, 0.0, 0.0),
        WorkspaceStyle::SlideFade => shifted(alpha, offset * w * 0.2, 0.0),
        WorkspaceStyle::Zoom => zoomed(alpha, 1.0 - 0.15 * offset),
        WorkspaceStyle::Stack if in_front(style, incoming, dir) => shifted(1.0, offset * w, 0.0),
        WorkspaceStyle::Stack => zoomed(0.4 + 0.6 * alpha, 0.9 + 0.1 * alpha),
    }
}

/// Whether a workspace is drawn above the other one during a switch: the
/// higher index lies on top of the stack.
pub fn in_front(style: WorkspaceStyle, incoming: bool, dir: f64) -> bool {
    style == WorkspaceStyle::Stack && incoming == (dir > 0.0)
}

/// The `[animations]` section. The defaults are what sora does without one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationsConfig {
    pub window_open: Animation,
    pub window_close: Animation,
    pub window_move: Animation,
    pub minimize: Animation,
    pub restore: Animation,
    pub fullscreen: Animation,
    pub floating: Animation,
    pub special: Animation,
    pub layer_open: Animation,
    pub layer_close: Animation,
    pub workspace: Animation,
    pub workspace_style: WorkspaceStyle,
    pub border: Animation,
    pub pulse: Animation,
    pub dim: Animation,
}

impl Default for AnimationsConfig {
    fn default() -> Self {
        let motion = Animation::new(true, Style::None, 18.0);
        Self {
            window_open: Animation::new(true, Style::Zoom, 18.0),
            window_close: Animation::new(true, Style::Zoom, 24.0),
            window_move: motion,
            minimize: Animation::new(false, Style::Zoom, 22.0),
            restore: Animation::new(false, Style::Zoom, 18.0),
            fullscreen: motion,
            floating: motion,
            special: Animation::new(false, Style::Slide, 18.0),
            layer_open: Animation::new(false, Style::Slide, 20.0),
            layer_close: Animation::new(false, Style::Slide, 26.0),
            workspace: Animation::new(true, Style::None, 16.0),
            workspace_style: WorkspaceStyle::Slide,
            border: Animation::new(false, Style::None, 18.0),
            pulse: Animation::new(false, Style::None, 14.0).strength(0.012),
            dim: Animation::new(false, Style::None, 16.0).strength(0.15),
        }
    }
}

fn number(table: &dyn TableLike, key: &str) -> Option<f64> {
    let item = table.get(key)?;
    item.as_float()
        .or_else(|| item.as_integer().map(|value| value as f64))
        .filter(|value| value.is_finite())
}

/// Parses `key`, warning about a name that `parse` does not know.
fn named<T>(
    table: &dyn TableLike,
    event: &str,
    key: &str,
    parse: impl Fn(&str) -> Option<T>,
) -> Option<T> {
    let name = table.get(key)?.as_str()?;
    let value = parse(name);
    if value.is_none() {
        tracing::warn!(event, key, name, "config: unknown animation setting");
    }
    value
}

impl AnimationsConfig {
    pub fn parse(section: &dyn TableLike) -> Self {
        let mut config = Self::default();
        let mut curves: Vec<(String, Curve)> = Vec::new();
        if let Some(table) = section.get("curves").and_then(Item::as_table_like) {
            for (name, item) in table.iter() {
                match Curve::parse(item) {
                    Some(curve) => curves.push((name.to_string(), curve)),
                    None => tracing::warn!(name, "config: invalid animation curve"),
                }
            }
        }
        let curve = |name: &str| {
            curves
                .iter()
                .find(|(known, _)| known == name)
                .map(|(_, curve)| *curve)
                .or_else(|| Curve::preset(name))
        };
        let table = |event: &str| section.get(event).and_then(Item::as_table_like);
        let read = |event: &str, animation: &mut Animation| {
            let Some(table) = table(event) else {
                return;
            };
            // Naming an event turns it on.
            animation.enabled = table.get("enabled").and_then(Item::as_bool).unwrap_or(true);
            if event != "workspace"
                && let Some(style) = named(table, event, "style", Style::parse)
            {
                animation.style = style;
            }
            if let Some(side) = named(table, event, "side", Side::parse) {
                animation.side = side;
            }
            if let Some(curve) = named(table, event, "curve", curve) {
                animation.curve = curve;
            }
            if let Some(speed) = number(table, "speed") {
                animation.speed = speed.clamp(0.05, 20.0);
            }
            if let Some(duration) = number(table, "duration") {
                animation.duration = duration.clamp(1.0, 10_000.0);
            }
            if let Some(scale) = number(table, "scale") {
                animation.scale = Some(scale.clamp(0.0, 2.0));
            }
            if let Some(strength) = number(table, "strength") {
                animation.strength = strength.clamp(0.0, 1.0);
            }
        };
        read("window_move", &mut config.window_move);
        // Both are special cases of a move and follow it unless set.
        config.fullscreen = config.window_move;
        config.floating = config.window_move;
        for (event, animation) in [
            ("window_open", &mut config.window_open),
            ("window_close", &mut config.window_close),
            ("minimize", &mut config.minimize),
            ("restore", &mut config.restore),
            ("fullscreen", &mut config.fullscreen),
            ("floating", &mut config.floating),
            ("special", &mut config.special),
            ("layer_open", &mut config.layer_open),
            ("layer_close", &mut config.layer_close),
            ("workspace", &mut config.workspace),
            ("border", &mut config.border),
            ("pulse", &mut config.pulse),
            ("dim", &mut config.dim),
        ] {
            read(event, animation);
        }
        if let Some(style) = table("workspace")
            .and_then(|table| named(table, "workspace", "style", WorkspaceStyle::parse))
        {
            config.workspace_style = style;
        }

        let on = section
            .get("enabled")
            .and_then(Item::as_bool)
            .unwrap_or(true);
        let speed = number(section, "speed").map_or(1.0, |speed| speed.clamp(0.05, 20.0));
        for animation in config.all_mut() {
            animation.enabled &= on;
            animation.speed *= speed;
        }
        config
    }

    fn all_mut(&mut self) -> [&mut Animation; 14] {
        [
            &mut self.window_open,
            &mut self.window_close,
            &mut self.window_move,
            &mut self.minimize,
            &mut self.restore,
            &mut self.fullscreen,
            &mut self.floating,
            &mut self.special,
            &mut self.layer_open,
            &mut self.layer_close,
            &mut self.workspace,
            &mut self.border,
            &mut self.pulse,
            &mut self.dim,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: (i32, i32) = (1000, 800);

    fn parse(text: &str) -> AnimationsConfig {
        let doc = text.parse::<toml_edit::DocumentMut>().unwrap();
        AnimationsConfig::parse(doc["animations"].as_table_like().unwrap())
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn an_empty_section_changes_nothing() {
        assert_eq!(parse("[animations]"), AnimationsConfig::default());
        let off = parse("[animations]\nenabled = false\n[animations.dim]");
        assert!(!off.window_open.enabled && !off.dim.enabled);
    }

    #[test]
    fn parses_events_and_custom_curves() {
        let config = parse(
            r#"
            [animations]
            speed = 2.0
            [animations.curves]
            soft = { stiffness = 400, damping = 0.7 }
            mine = [0.2, 0, 0, 1.2]
            broken = [1, 2]
            [animations.window_open]
            style = "slide"
            side = "left"
            curve = "soft"
            [animations.window_move]
            curve = "mine"
            duration = 300
            [animations.workspace]
            style = "stack"
            [animations.layer_open]
            style = "nonsense"
            curve = "broken"
            "#,
        );
        assert_eq!(config.window_open.style, Style::Slide);
        assert_eq!(config.window_open.side, Side::Left);
        let soft = Timing::Spring {
            omega: 40.0,
            damping: 0.7,
        };
        assert_eq!(config.window_open.timing(), soft);
        let mine = Timing::Bezier {
            points: [0.2, 0.0, 0.0, 1.2],
            seconds: 0.15,
        };
        assert_eq!(config.window_move.timing(), mine);
        assert_eq!(config.fullscreen.timing(), mine);
        assert_eq!(config.workspace_style, WorkspaceStyle::Stack);
        // Unknown names keep the defaults; the table still enables the event.
        assert!(config.layer_open.enabled && !config.layer_close.enabled);
        assert_eq!(config.layer_open.style, Style::Slide);
    }

    #[test]
    fn beziers_start_and_end_in_place() {
        for name in [
            "linear",
            "ease",
            "ease-in",
            "ease-out",
            "expo-out",
            "overshoot",
        ] {
            let Some(Curve::Bezier(points)) = Curve::preset(name) else {
                panic!("{name}");
            };
            assert!(bezier(points, 0.0).abs() < 1e-3, "{name}");
            assert!((bezier(points, 1.0) - 1.0).abs() < 1e-3, "{name}");
        }
        assert!((bezier([0.0, 0.0, 1.0, 1.0], 0.3) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn every_style_ends_exactly_in_place() {
        let window = rect(100, 50, 301, 203);
        for style in [
            Style::None,
            Style::Fade,
            Style::Zoom,
            Style::Popin,
            Style::Slide,
            Style::Drop,
            Style::Squash,
        ] {
            let animation = Animation::new(true, style, 18.0);
            let pose = animation.pose(1.0, window, OUTPUT.into());
            assert_eq!(pose, Pose::IDENTITY, "{style:?}");
            if style != Style::None {
                let hidden = animation.pose(0.0, window, OUTPUT.into());
                assert_eq!(hidden.alpha, 0.0, "{style:?}");
            }
        }
    }

    #[test]
    fn slide_picks_the_edge_a_surface_belongs_to() {
        let output = OUTPUT.into();
        let side = |rect| Side::Auto.resolve(rect, output);
        assert_eq!(side(rect(0, 0, 1000, 30)), Side::Top);
        assert_eq!(side(rect(0, 770, 1000, 30)), Side::Bottom);
        assert_eq!(side(rect(690, 10, 300, 80)), Side::Right);
        assert_eq!(side(rect(0, 0, 1000, 800)), Side::Auto);
        // The hidden pose is completely off the output.
        let bar = rect(0, 770, 1000, 30);
        let pose = Animation::new(true, Style::Slide, 18.0).pose(0.0, bar, output);
        assert_eq!(pose.map.rect(bar), rect(0, 800, 1000, 30));
    }

    #[test]
    fn shifts_keep_sizes_and_zooms_keep_neighbours_adjacent() {
        let left = rect(-7, 3, 101, 57);
        let right = rect(94, 3, 33, 57);
        for step in 0..50 {
            let shift = Affine::shifted(step as f64 * 0.37 - 9.0, 0.5);
            assert_eq!(shift.rect(left).size, left.size);
            let zoom = Affine::scaled((0.8, 0.9), (40.0, 30.0)).then(shift);
            let edge = zoom.rect(left).loc.x + zoom.rect(left).size.w;
            assert_eq!(edge, zoom.rect(right).loc.x);
        }
    }

    #[test]
    fn workspaces_swap_places() {
        for style in [
            WorkspaceStyle::None,
            WorkspaceStyle::Slide,
            WorkspaceStyle::SlideVert,
            WorkspaceStyle::Fade,
            WorkspaceStyle::SlideFade,
            WorkspaceStyle::Zoom,
            WorkspaceStyle::Stack,
        ] {
            for dir in [-1.0, 1.0] {
                let arrived = workspace_pose(style, 1.0, true, dir, OUTPUT.into());
                assert_eq!(arrived.alpha, 1.0);
                let window = rect(10, 20, 300, 200);
                assert_eq!(arrived.map.rect(window), window, "{style:?}");
                // Switching starts from the untouched old workspace.
                let leaving = workspace_pose(style, 0.0, false, dir, OUTPUT.into());
                assert_eq!(leaving.map.rect(window), window, "{style:?}");
            }
        }
    }
}
