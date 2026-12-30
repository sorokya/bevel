/// An 8-bit-per-channel sRGB color with straight alpha.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha; `0xff` is opaque.
    pub a: u8,
}

impl Color {
    /// A colour from its four channels.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// An opaque color from a `0xRRGGBB` value.
    pub const fn rgb(value: u32) -> Self {
        Self::new((value >> 16) as u8, (value >> 8) as u8, value as u8, 0xff)
    }
}

impl Color {
    /// Parses `"#rrggbb"` or `"#rrggbbaa"`.
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        Some(if hex.len() == 6 {
            Self::rgb(value)
        } else {
            Self::new(
                (value >> 24) as u8,
                (value >> 16) as u8,
                (value >> 8) as u8,
                value as u8,
            )
        })
    }

    /// The color with its red, green and blue inverted (what XOR drawing with white gives).
    pub(crate) fn inverted(self) -> Self {
        Self::new(!self.r, !self.g, !self.b, self.a)
    }

    /// The border color for a color swatch filled with this color.
    ///
    /// A swatch is a filled square with a one-pixel border. The border is white for a dark
    /// fill and black for a light fill, so the square stays visible on light, dark and
    /// selected rows and for fills near the row background.
    pub fn swatch_border(self) -> Self {
        let luma = 299 * u32::from(self.r) + 587 * u32::from(self.g) + 114 * u32::from(self.b);
        if luma >= 128_000 {
            Self::rgb(0x000000)
        } else {
            Self::rgb(0xffffff)
        }
    }

    /// `"#rrggbb"`, or `"#rrggbbaa"` if the color isn't opaque.
    pub fn to_hex(self) -> String {
        if self.a == 0xff {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

/// Converts an RGB colour to hue (degrees, `0..360`), saturation and lightness (both
/// `0..1`). The colour dialogs and their `Color|Solid` preview use this; rounding is to the
/// nearest 8-bit channel, so `hsl_to_color(&color_to_hsl(c))` may move a channel by one.
pub fn color_to_hsl(color: Color) -> (f32, f32, f32) {
    let r = f32::from(color.r) / 255.0;
    let g = f32::from(color.g) / 255.0;
    let b = f32::from(color.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

/// Converts hue (degrees), saturation and lightness (`0..1`) to an RGB colour, clamping the
/// inputs. The inverse of [`color_to_hsl`].
pub fn hsl_to_color(hue: f32, saturation: f32, lightness: f32) -> Color {
    let h = hue.rem_euclid(360.0) / 60.0;
    let s = saturation.clamp(0.0, 1.0);
    let l = lightness.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let channel = |value: f32| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::new(channel(r), channel(g), channel(b), 0xff)
}

impl serde::Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> serde::Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        Color::from_hex(&text).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "invalid color {text:?}, expected \"#rrggbb\" or \"#rrggbbaa\""
            ))
        })
    }
}

/// A named colour role in the active [`Scheme`](crate::theme::classic::Scheme).
///
/// Widgets use [`TextColor::Role`] to follow the active theme and scheme, for example
/// [`ColorRole::ErrorText`] for validation messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorRole {
    /// `button_text`: labels, buttons and dialog faces.
    ButtonText,
    /// `window_text`: text in fields, lists and grids.
    WindowText,
    /// `gray_text`: disabled and secondary text.
    GrayText,
    /// `error_text`: validation and error text.
    ErrorText,
    /// `link`: hyperlinks.
    Link,
    /// `highlight_text`: text on a selected item.
    HighlightText,
}

impl ColorRole {
    /// The colour this role names in `scheme`.
    pub(crate) fn color(self, scheme: &crate::theme::classic::Scheme) -> Color {
        match self {
            ColorRole::ButtonText => scheme.button_text,
            ColorRole::WindowText => scheme.window_text,
            ColorRole::GrayText => scheme.gray_text,
            ColorRole::ErrorText => scheme.error_text,
            ColorRole::Link => scheme.link,
            ColorRole::HighlightText => scheme.highlight_text,
        }
    }
}

/// The colour a widget draws its text in: a role in the active colour scheme, or an explicit
/// RGB colour.
///
/// `TextColor` values are accepted by the text-colour builders and setters on
/// [`Label`](crate::Label), [`LinkLabel`](crate::LinkLabel) and [`Grid`](crate::Grid) cells. A [`Color`] and a
/// [`ColorRole`] convert into `TextColor` with `From`, so `label.text_color(Color::rgb(...))`
/// and `label.text_color(ColorRole::ErrorText)` both work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextColor {
    /// A named role resolved from the active scheme.
    Role(ColorRole),
    /// An explicit sRGB colour.
    Rgb(Color),
}

impl TextColor {
    /// Resolves this colour against `scheme`.
    pub(crate) fn resolve(self, scheme: &crate::theme::classic::Scheme) -> Color {
        match self {
            TextColor::Role(role) => role.color(scheme),
            TextColor::Rgb(color) => color,
        }
    }
}

impl From<Color> for TextColor {
    /// Wraps an explicit colour as [`TextColor::Rgb`].
    fn from(color: Color) -> Self {
        TextColor::Rgb(color)
    }
}

impl From<ColorRole> for TextColor {
    /// Wraps a scheme role as [`TextColor::Role`].
    fn from(role: ColorRole) -> Self {
        TextColor::Role(role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        for text in ["#0a246a", "#ffffe1", "#11223344"] {
            assert_eq!(Color::from_hex(text).unwrap().to_hex(), text);
        }
        assert_eq!(Color::from_hex("#C0C0C0"), Some(Color::rgb(0xc0c0c0)));
        assert_eq!(Color::from_hex("c0c0c0"), None);
        assert_eq!(Color::from_hex("#c0c0c"), None);
        assert_eq!(Color::from_hex("#+0c0c0"), None);
    }

    #[test]
    fn hsl_round_trips_rgb() {
        for value in [
            0x000000, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0x0a246a, 0x808080, 0x123456,
        ] {
            let color = Color::rgb(value);
            let (h, s, l) = color_to_hsl(color);
            let back = hsl_to_color(h, s, l);
            assert!(
                (i32::from(back.r) - i32::from(color.r)).abs() <= 1
                    && (i32::from(back.g) - i32::from(color.g)).abs() <= 1
                    && (i32::from(back.b) - i32::from(color.b)).abs() <= 1,
                "{color:?} -> {back:?} via ({h}, {s}, {l})"
            );
        }
    }

    #[test]
    fn rgb_unpacks_channels() {
        assert_eq!(Color::rgb(0x0a246a), Color::new(0x0a, 0x24, 0x6a, 0xff));
    }

    #[test]
    fn swatch_border_contrasts_with_light_and_dark_fills() {
        assert_eq!(Color::rgb(0x000000).swatch_border(), Color::rgb(0xffffff));
        assert_eq!(Color::rgb(0xffffff).swatch_border(), Color::rgb(0x000000));
        assert_eq!(Color::rgb(0x2a2a2a).swatch_border(), Color::rgb(0xffffff));
        assert_eq!(Color::rgb(0xf0f0f0).swatch_border(), Color::rgb(0x000000));
    }

    #[test]
    fn text_colors_resolve_scheme_roles_and_explicit_values() {
        let scheme = crate::theme::classic::Scheme::windows_standard();
        assert_eq!(
            TextColor::Role(ColorRole::ErrorText).resolve(&scheme),
            scheme.error_text
        );
        assert_eq!(
            TextColor::Role(ColorRole::GrayText).resolve(&scheme),
            scheme.gray_text
        );
        assert_eq!(
            TextColor::Role(ColorRole::HighlightText).resolve(&scheme),
            scheme.highlight_text
        );
        let explicit = Color::rgb(0x123456);
        assert_eq!(TextColor::from(explicit), TextColor::Rgb(explicit));
        assert_eq!(TextColor::from(explicit).resolve(&scheme), explicit);
        assert_eq!(
            TextColor::from(ColorRole::Link),
            TextColor::Role(ColorRole::Link)
        );
    }
}
