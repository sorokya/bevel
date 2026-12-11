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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_unpacks_channels() {
        assert_eq!(Color::rgb(0x0a246a), Color::new(0x0a, 0x24, 0x6a, 0xff));
    }
}
