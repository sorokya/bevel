/// An 8-bit-per-channel sRGB color with straight alpha.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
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

    /// `"#rrggbb"`, or `"#rrggbbaa"` if the color isn't opaque.
    /// The color with its red, green and blue inverted (what XOR drawing with white gives).
    pub(crate) fn inverted(self) -> Self {
        Self::new(!self.r, !self.g, !self.b, self.a)
    }

    pub fn to_hex(self) -> String {
        if self.a == 0xff {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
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
    fn rgb_unpacks_channels() {
        assert_eq!(Color::rgb(0x0a246a), Color::new(0x0a, 0x24, 0x6a, 0xff));
    }
}
