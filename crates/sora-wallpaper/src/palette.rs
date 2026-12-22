//! Turns a picture into a dark colour scheme. Works in OKLCH, where equal
//! lightness looks equally bright for every hue, so contrast does not depend on
//! the picture.

use std::f32::consts::TAU;

use image::RgbImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `rrggbb`
    pub fn hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// Lightness 0..1, chroma 0..~0.37, hue in turns 0..1.
#[derive(Debug, Clone, Copy)]
struct Lch {
    l: f32,
    c: f32,
    h: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub outline: Rgb,
    pub muted: Rgb,
    pub foreground: Rgb,
    pub accent: Rgb,
    pub accent_dim: Rgb,
    pub alert: Rgb,
    /// The 16 terminal colours.
    pub ansi: [Rgb; 16],
}

/// Hues of red, green, yellow, blue, magenta and cyan, in turns.
const ANSI_HUES: [f32; 6] = [0.07, 0.40, 0.24, 0.69, 0.92, 0.54];
const HUE_BINS: usize = 36;
/// Below this a pixel counts as grey.
const GREY: f32 = 0.025;

impl Palette {
    pub fn from_picture(picture: &RgbImage) -> Self {
        let (hue, chroma) = dominant(picture);
        let tone = |l: f32, c: f32| to_rgb(Lch { l, c, h: hue });
        // A grey picture gives a grey theme, not one tinted by noise.
        let tint = |c: f32| c.min(chroma);
        let accent = chroma.clamp(0.0, 0.15);
        let foreground = tone(0.88, tint(0.02));
        let background = tone(0.15, tint(0.015));

        let mut ansi = [background; 16];
        ansi[0] = tone(0.22, tint(0.02));
        ansi[8] = tone(0.55, tint(0.03));
        ansi[7] = tone(0.80, tint(0.02));
        ansi[15] = tone(0.94, tint(0.015));
        // Colours keep their meaning (red stays red) but lean towards the
        // picture and are as vivid as it is.
        let vivid = 0.06 + accent * 0.45;
        for (index, ansi_hue) in ANSI_HUES.into_iter().enumerate() {
            let turn = (hue - ansi_hue + 0.5).rem_euclid(1.0) - 0.5;
            let lean = if chroma > GREY {
                turn.clamp(-0.04, 0.04)
            } else {
                0.0
            };
            let h = ansi_hue + lean;
            ansi[index + 1] = to_rgb(Lch {
                l: 0.68,
                c: vivid,
                h,
            });
            ansi[index + 9] = to_rgb(Lch {
                l: 0.78,
                c: vivid,
                h,
            });
        }

        Self {
            background,
            surface: tone(0.24, tint(0.025)),
            outline: tone(0.40, tint(0.04)),
            muted: tone(0.66, tint(0.03)),
            foreground,
            accent: tone(0.76, accent),
            accent_dim: tone(0.60, accent * 0.8),
            alert: to_rgb(Lch {
                l: 0.68,
                c: 0.16,
                h: 0.07,
            }),
            ansi,
        }
    }
}

/// Hue and chroma of the colour that shapes the picture: large areas and vivid
/// ones both count, near-black and near-white ones hardly.
fn dominant(picture: &RgbImage) -> (f32, f32) {
    let mut bins = [0.0f32; HUE_BINS];
    let mut colours = Vec::new();
    for pixel in picture.pixels() {
        let colour = from_rgb(Rgb(pixel[0], pixel[1], pixel[2]));
        if colour.c < GREY {
            continue;
        }
        let weight = colour.c * (1.0 - (colour.l - 0.6).abs() * 1.6).max(0.05);
        bins[(colour.h * HUE_BINS as f32) as usize % HUE_BINS] += weight;
        colours.push((colour, weight));
    }
    let pixels = (picture.width() * picture.height()) as usize;
    if colours.len() * 50 < pixels || colours.is_empty() {
        return (0.0, 0.0);
    }

    // Neighbours count too, or a colour on a bin border would be split.
    let score =
        |bin: usize| bins[(bin + HUE_BINS - 1) % HUE_BINS] + bins[bin] + bins[(bin + 1) % HUE_BINS];
    let best = (0..HUE_BINS)
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))
        .unwrap_or(0);
    let centre = (best as f32 + 0.5) / HUE_BINS as f32;
    let (mut offset, mut chroma, mut total) = (0.0, 0.0, 0.0);
    for (colour, weight) in colours {
        let turn = (colour.h - centre + 0.5).rem_euclid(1.0) - 0.5;
        if turn.abs() <= 1.5 / HUE_BINS as f32 {
            offset += turn * weight;
            chroma += colour.c * weight;
            total += weight;
        }
    }
    if total <= 0.0 {
        return (0.0, 0.0);
    }
    let hue = (centre + offset / total).rem_euclid(1.0);
    // Paintings and photos are duller than an accent has to be.
    (hue, (chroma / total * 1.4).max(0.07))
}

fn from_rgb(rgb: Rgb) -> Lch {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(rgb.0), linear(rgb.1), linear(rgb.2));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    Lch {
        l: lightness,
        c: a.hypot(b),
        h: (b.atan2(a) / TAU).rem_euclid(1.0),
    }
}

/// Gives up chroma until the colour can be shown; lightness always stays.
fn to_rgb(mut colour: Lch) -> Rgb {
    loop {
        let (sin, cos) = (colour.h * TAU).sin_cos();
        let (a, b) = (colour.c * cos, colour.c * sin);
        let l = (colour.l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (colour.l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (colour.l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let linear = [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ];
        if colour.c < 0.002 || linear.iter().all(|v| (-0.001..=1.001).contains(v)) {
            let [r, g, b] = linear.map(|v| {
                let v = v.clamp(0.0, 1.0);
                let v = if v <= 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                };
                (v * 255.0).round() as u8
            });
            return Rgb(r, g, b);
        }
        colour.c *= 0.95;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb as Pixel;

    fn plain(r: u8, g: u8, b: u8) -> Palette {
        Palette::from_picture(&RgbImage::from_pixel(32, 32, Pixel([r, g, b])))
    }

    /// WCAG contrast ratio.
    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let luminance = |c: Rgb| {
            let l = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * l(c.0) + 0.7152 * l(c.1) + 0.0722 * l(c.2)
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn conversion_round_trips() {
        for rgb in [
            Rgb(0, 0, 0),
            Rgb(255, 255, 255),
            Rgb(200, 30, 90),
            Rgb(3, 120, 250),
        ] {
            let back = to_rgb(from_rgb(rgb));
            for (a, b) in [(rgb.0, back.0), (rgb.1, back.1), (rgb.2, back.2)] {
                assert!(a.abs_diff(b) <= 1, "{rgb:?} became {back:?}");
            }
        }
    }

    #[test]
    fn text_is_readable_on_every_picture() {
        for r in [0, 128, 255] {
            for g in [0, 128, 255] {
                for b in [0, 128, 255] {
                    let p = plain(r, g, b);
                    assert!(contrast(p.foreground, p.background) >= 10.0);
                    for colour in [p.accent, p.muted, p.alert].iter().chain(&p.ansi[1..8]) {
                        assert!(contrast(*colour, p.background) >= 4.5, "{r} {g} {b}: {p:?}");
                    }
                    assert!(contrast(p.ansi[8], p.background) >= 3.0);
                }
            }
        }
    }

    #[test]
    fn accent_follows_the_picture() {
        let red = plain(170, 40, 40).accent;
        assert!(red.0 > red.1 && red.0 > red.2);
        let blue = plain(30, 60, 160).accent;
        assert!(blue.2 > blue.0 && blue.2 > blue.1);
    }

    #[test]
    fn a_large_area_beats_a_small_vivid_spot() {
        let picture = RgbImage::from_fn(100, 100, |x, y| {
            Pixel(if x < 10 && y < 10 {
                [255, 160, 0]
            } else {
                [60, 120, 90]
            })
        });
        let accent = Palette::from_picture(&picture).accent;
        assert!(accent.1 > accent.0, "green, not orange: {accent:?}");
    }

    #[test]
    fn grey_pictures_give_a_grey_theme() {
        for value in [0, 90, 255] {
            let accent = plain(value, value, value).accent;
            assert!(accent.0.abs_diff(accent.1) <= 2 && accent.1.abs_diff(accent.2) <= 2);
        }
        Palette::from_picture(&RgbImage::new(0, 0));
    }

    #[test]
    fn terminal_colours_keep_their_meaning() {
        for (r, g, b) in [(30, 60, 160), (170, 40, 40), (60, 120, 90), (128, 128, 128)] {
            let ansi = plain(r, g, b).ansi;
            assert!(
                ansi[1].0 > ansi[1].1 && ansi[1].0 > ansi[1].2,
                "red {:?}",
                ansi[1]
            );
            assert!(
                ansi[2].1 > ansi[2].0 && ansi[2].1 > ansi[2].2,
                "green {:?}",
                ansi[2]
            );
            assert!(ansi[4].2 > ansi[4].0, "blue {:?}", ansi[4]);
        }
    }
}
