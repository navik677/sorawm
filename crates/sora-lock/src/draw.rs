//! Draws the lock screen into a pixmap.

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, fontdb::Database,
};
use tiny_skia::{
    FillRule, Paint, Path, PathBuilder, Pixmap, PixmapPaint, PremultipliedColorU8, Rect, Stroke,
    Transform,
};

use crate::{
    entry::Status,
    i18n::Lang,
    settings::{Color, Settings},
};

/// Space the elements need, in logical pixels; smaller outputs scale them down.
const DESIGN: (f32, f32) = (640.0, 480.0);
const FIELD: (f32, f32) = (360.0, 56.0);
const DOT_RADIUS: f32 = 5.0;
const DOT_STEP: f32 = 18.0;

/// Everything on the screen that changes while it is locked.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub clock: String,
    pub date: String,
    pub layout: String,
    pub dots: usize,
    pub caps_lock: bool,
    pub status: Status,
}

pub struct Painter {
    fonts: FontSystem,
    glyphs: SwashCache,
}

impl Painter {
    pub fn new(lang: Lang) -> Self {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        Self {
            fonts: FontSystem::new_with_locale_and_db(lang.tag().to_string(), fonts),
            glyphs: SwashCache::new(),
        }
    }

    /// `picture` must already have the size of the target, see [`cover`].
    pub fn render(
        &mut self,
        target: &mut Pixmap,
        scale: f32,
        picture: Option<&Pixmap>,
        settings: &Settings,
        lang: Lang,
        view: &View,
    ) {
        let background = settings.background;
        target.fill(tiny_skia::Color::from_rgba8(
            background.r,
            background.g,
            background.b,
            255,
        ));
        if let Some(picture) = picture {
            target.draw_pixmap(
                0,
                0,
                picture.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }

        let (width, height) = (target.width() as f32, target.height() as f32);
        // One design pixel in target pixels.
        let unit = scale.min(width / DESIGN.0).min(height / DESIGN.1);
        let (cx, cy) = (width / 2.0, height / 2.0);
        let font = settings.font.as_deref();
        let text_color = settings.text_color;
        let texts = lang.texts();

        if settings.show_clock {
            let style = Style::new(88.0 * unit, text_color, font)
                .light()
                .shadow(unit);
            self.text(
                target,
                &view.clock,
                (cx, cy - 140.0 * unit),
                Align::Center,
                style,
            );
        }
        if settings.show_date {
            let style = Style::new(22.0 * unit, text_color, font).shadow(unit);
            self.text(
                target,
                &view.date,
                (cx, cy - 68.0 * unit),
                Align::Center,
                style,
            );
        }

        let field_y = cy + 20.0 * unit;
        let (field_w, field_h) = (FIELD.0 * unit, FIELD.1 * unit);
        if settings.show_input {
            let border = match view.status {
                Status::Wrong => settings.error_color,
                Status::Checking => faded(settings.accent_color, 0.5),
                Status::Idle => settings.accent_color,
            };
            let rect = (
                cx - field_w / 2.0,
                field_y - field_h / 2.0,
                field_w,
                field_h,
            );
            panel(target, rect, settings.input_color, border, unit);

            let left = cx - field_w / 2.0 + 22.0 * unit;
            if view.dots == 0 {
                let style = Style::new(18.0 * unit, faded(text_color, 0.55), font);
                self.text(target, texts.password, (left, field_y), Align::Left, style);
            }
            let room = ((field_w - 44.0 * unit) / (DOT_STEP * unit)) as usize;
            let mut dots = PathBuilder::new();
            for index in 0..view.dots.min(room) {
                let x = left + (DOT_RADIUS + index as f32 * DOT_STEP) * unit;
                dots.push_circle(x, field_y, DOT_RADIUS * unit);
            }
            fill(target, dots.finish(), text_color);
        }

        if settings.show_layout {
            let style = Style::new(18.0 * unit, text_color, font);
            let badge_w = (self.width(&view.layout, &style) + 28.0 * unit).max(field_h);
            let x = if settings.show_input {
                cx + (FIELD.0 / 2.0 + 12.0) * unit
            } else {
                cx - badge_w / 2.0
            };
            let border = faded(text_color, 0.25);
            let rect = (x, field_y - field_h / 2.0, badge_w, field_h);
            panel(target, rect, settings.input_color, border, unit);
            let center = (x + badge_w / 2.0, field_y);
            self.text(target, &view.layout, center, Align::Center, style);
        }

        if settings.show_status {
            let mut lines = Vec::new();
            match view.status {
                Status::Checking => lines.push((texts.checking, text_color)),
                Status::Wrong => lines.push((texts.wrong, settings.error_color)),
                Status::Idle => {}
            }
            if view.caps_lock {
                lines.push((texts.caps_lock, text_color));
            }
            for (index, (line, color)) in lines.into_iter().enumerate() {
                let y = field_y + (54.0 + index as f32 * 26.0) * unit;
                let style = Style::new(17.0 * unit, color, font).shadow(unit);
                self.text(target, line, (cx, y), Align::Center, style);
            }
        }
    }

    fn shape(&mut self, text: &str, style: &Style) -> Buffer {
        // cosmic-text does not accept a zero line height.
        let size = style.size.max(1.0);
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.25));
        let family = style.font.map_or(Family::SansSerif, Family::Name);
        let attrs = Attrs::new().family(family).weight(style.weight);
        buffer.set_text(&mut self.fonts, text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    fn width(&mut self, text: &str, style: &Style) -> f32 {
        line_width(&self.shape(text, style))
    }

    /// Draws one line, vertically centred on `at`.
    fn text(
        &mut self,
        target: &mut Pixmap,
        text: &str,
        at: (f32, f32),
        align: Align,
        style: Style,
    ) {
        let buffer = self.shape(text, &style);
        let x = match align {
            Align::Left => at.0,
            Align::Center => at.0 - line_width(&buffer) / 2.0,
        };
        let y = at.1 - buffer.metrics().line_height / 2.0;
        // Keeps text readable on a bright picture.
        if let Some(offset) = style.shadow {
            let shadow = Color::new(0, 0, 0, 0x90);
            self.glyphs(target, &buffer, (x + offset, y + offset), shadow);
        }
        self.glyphs(target, &buffer, (x, y), style.color);
    }

    fn glyphs(&mut self, target: &mut Pixmap, buffer: &Buffer, at: (f32, f32), color: Color) {
        let (width, height) = (target.width() as i32, target.height() as i32);
        let origin = (at.0.round() as i32, at.1.round() as i32);
        let color = cosmic_text::Color::rgba(color.r, color.g, color.b, color.a);
        let pixels = target.pixels_mut();
        buffer.draw(
            &mut self.fonts,
            &mut self.glyphs,
            color,
            |x, y, w, h, color| {
                for y in origin.1 + y..origin.1 + y + h as i32 {
                    for x in origin.0 + x..origin.0 + x + w as i32 {
                        if (0..width).contains(&x) && (0..height).contains(&y) {
                            blend(&mut pixels[(y * width + x) as usize], color);
                        }
                    }
                }
            },
        );
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
}

struct Style<'a> {
    size: f32,
    color: Color,
    font: Option<&'a str>,
    weight: Weight,
    shadow: Option<f32>,
}

impl<'a> Style<'a> {
    fn new(size: f32, color: Color, font: Option<&'a str>) -> Self {
        Self {
            size,
            color,
            font,
            weight: Weight::NORMAL,
            shadow: None,
        }
    }

    fn light(self) -> Self {
        Self {
            weight: Weight::LIGHT,
            ..self
        }
    }

    fn shadow(self, unit: f32) -> Self {
        Self {
            shadow: Some((1.5 * unit).max(1.0)),
            ..self
        }
    }
}

fn line_width(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max)
}

fn faded(color: Color, factor: f32) -> Color {
    Color {
        a: (f32::from(color.a) * factor) as u8,
        ..color
    }
}

/// Source-over for one glyph pixel. The target is always opaque.
fn blend(pixel: &mut PremultipliedColorU8, color: cosmic_text::Color) {
    let alpha = u32::from(color.a());
    let mix = |new: u8, old: u8| {
        ((u32::from(new) * alpha + u32::from(old) * (255 - alpha) + 127) / 255) as u8
    };
    let (r, g, b) = (
        mix(color.r(), pixel.red()),
        mix(color.g(), pixel.green()),
        mix(color.b(), pixel.blue()),
    );
    if let Some(mixed) = PremultipliedColorU8::from_rgba(r, g, b, 255) {
        *pixel = mixed;
    }
}

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint
}

fn fill(target: &mut Pixmap, path: Option<Path>, color: Color) {
    if let Some(path) = path {
        target.fill_path(
            &path,
            &paint(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// A filled box with fully rounded ends.
fn panel(
    target: &mut Pixmap,
    (x, y, w, h): (f32, f32, f32, f32),
    color: Color,
    border: Color,
    unit: f32,
) {
    let Some(path) = pill(x, y, w, h) else {
        return;
    };
    fill(target, Some(path.clone()), color);
    let stroke = Stroke {
        width: 2.0 * unit,
        ..Stroke::default()
    };
    target.stroke_path(&path, &paint(border), &stroke, Transform::identity(), None);
}

fn pill(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    Rect::from_xywh(x, y, w, h)?;
    let r = h.min(w) / 2.0;
    // Distance of the control points that makes a cubic look like an arc.
    let k = r * (1.0 - 0.552_284_8);
    let (right, bottom) = (x + w, y + h);
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - k, y, right, y + k, right, y + r);
    path.line_to(right, bottom - r);
    path.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    path.line_to(x, y + r);
    path.cubic_to(x, y + k, x + k, y, x + r, y);
    path.close();
    path.finish()
}

/// Scales a picture to cover `width` × `height` and cuts off the rest.
pub fn cover(picture: &image::RgbImage, width: u32, height: u32) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width, height)?;
    let (pw, ph) = (f64::from(picture.width()), f64::from(picture.height()));
    if pw < 1.0 || ph < 1.0 {
        return None;
    }
    let factor = (f64::from(width) / pw).max(f64::from(height) / ph);
    let crop_w = ((f64::from(width) / factor).round() as u32).clamp(1, picture.width());
    let crop_h = ((f64::from(height) / factor).round() as u32).clamp(1, picture.height());
    let left = (picture.width() - crop_w) / 2;
    let top = (picture.height() - crop_h) / 2;
    let part = image::imageops::crop_imm(picture, left, top, crop_w, crop_h);
    let scaled =
        image::imageops::resize(&*part, width, height, image::imageops::FilterType::Triangle);
    for (pixel, source) in pixmap.pixels_mut().iter_mut().zip(scaled.pixels()) {
        let [r, g, b] = source.0;
        *pixel = PremultipliedColorU8::from_rgba(r, g, b, 255)?;
    }
    Some(pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View {
            clock: "21:47".to_string(),
            date: Lang::Uk.date(2, 22, 11),
            layout: "UA".to_string(),
            dots: 3,
            caps_lock: true,
            status: Status::Idle,
        }
    }

    fn render(size: (u32, u32), settings: &Settings, view: &View) -> Pixmap {
        let mut target = Pixmap::new(size.0, size.1).unwrap();
        Painter::new(Lang::Uk).render(&mut target, 1.0, None, settings, Lang::Uk, view);
        target
    }

    fn hidden() -> Settings {
        Settings {
            show_clock: false,
            show_date: false,
            show_input: false,
            show_layout: false,
            show_status: false,
            ..Settings::default()
        }
    }

    // Texts are not checked here: a CI machine may have no fonts at all.
    #[test]
    fn hidden_elements_leave_only_the_background() {
        let empty = render((800, 600), &hidden(), &view());
        let first = empty.pixels()[0];
        assert!(empty.pixels().iter().all(|pixel| *pixel == first));

        for settings in [
            Settings {
                show_input: true,
                ..hidden()
            },
            Settings {
                show_layout: true,
                ..hidden()
            },
        ] {
            assert_ne!(render((800, 600), &settings, &view()), empty);
        }
    }

    #[test]
    fn field_shows_typing_and_a_rejected_password() {
        let settings = Settings {
            show_input: true,
            ..hidden()
        };
        let normal = render((800, 600), &settings, &view());
        let more = View { dots: 4, ..view() };
        assert_ne!(render((800, 600), &settings, &more), normal);
        let wrong = View {
            status: Status::Wrong,
            ..view()
        };
        assert_ne!(render((800, 600), &settings, &wrong), normal);
    }

    #[test]
    fn long_passwords_stay_inside_the_field() {
        let settings = Settings {
            show_input: true,
            ..hidden()
        };
        let dots = |dots| render((800, 600), &settings, &View { dots, ..view() });
        assert_eq!(dots(100), dots(500));
    }

    #[test]
    fn tiny_outputs_do_not_panic() {
        for size in [(1, 1), (3, 200), (200, 3), (64, 48)] {
            render(size, &Settings::default(), &view());
        }
    }

    #[test]
    fn pictures_cover_the_output_without_distortion() {
        // Left third red, the rest blue.
        let picture = image::RgbImage::from_fn(300, 100, |x, _| {
            image::Rgb(if x < 100 { [255, 0, 0] } else { [0, 0, 255] })
        });
        let square = cover(&picture, 50, 50).unwrap();
        assert!(
            square.pixels().iter().all(|p| p.blue() > 200),
            "centre crop"
        );
        let same = cover(&picture, 300, 100).unwrap();
        assert_eq!(same.pixels()[0].red(), 255);
        assert!(cover(&picture, 1, 900).is_some());
        assert!(cover(&image::RgbImage::new(0, 0), 10, 10).is_none());
    }
}
