//! Pre-drawn bitmap fonts in bevel's `.bvf` format (DESIGN.md §9.1), produced by
//! `tools/fontgen`.
//!
//! # Format
//!
//! All integers are little-endian.
//!
//! ```text
//! header:
//!     magic          b"BVLF"
//!     version        u8       1 or 2
//!     strike_count   u8
//!
//! strike (version 1):
//!     name_len   u16, name: UTF-8 bytes
//!     point_size u16          nominal size at 96 DPI
//!     height     u16          line (cell) height in pixels
//!     ascent     u16          baseline offset from the top of the cell
//!     bits       u8           1 = 1-bit coverage (rows packed MSB first, each row padded
//!                             to a whole byte); 8 = one coverage byte per pixel
//!     glyph_count u32
//!     glyph × glyph_count:
//!         codepoint u32
//!         advance   u16       pen movement after the glyph
//!         left      i16       bitmap offset from the pen position
//!         top       i16       bitmap offset from the top of the cell
//!         width     u16, height u16
//!         offset    u32       start of the bitmap in the strike's data
//!     data_len   u32, data: bytes
//!
//! strike (version 2): the version-1 fields, except that after `bits` come
//!     scale      u8           1 = a 96 DPI strike, 2 = a 192 DPI strike
//!     weight     u16          400 (regular) or 700 (bold)
//! and the strike ends with a kerning table:
//!     kern_count u32
//!     kern × kern_count:
//!         left   u32          codepoint of the left glyph
//!         right  u32          codepoint of the right glyph
//!         amount i16          pen adjustment, in strike pixels (may be negative)
//! ```
//!
//! A version-2 strike's glyph metrics are in its own pixels: a scale-2 strike's advance,
//! bearings and bitmaps are twice the size of a scale-1 strike drawn at the same point size.
//! The runtime divides them by `scale` for layout, which stays in logical pixels at 96 DPI.

use std::{collections::HashMap, sync::Arc};

use crate::{Error, error::ErrorKind};

const MAGIC: &[u8; 4] = b"BVLF";
const VERSION_1: u8 = 1;
const VERSION_2: u8 = 2;

/// A font: one or more pre-drawn sizes ("strikes") of a typeface.
///
/// Fonts are shipped separately from bevel with their own licenses; load one with
/// [`Font::from_bytes`] and install it with [`Ui::set_font`](crate::Ui::set_font).
#[derive(Clone)]
pub struct Font {
    pub(crate) strikes: Arc<Vec<Strike>>,
}

/// One pre-drawn size in a [`Font`], as reported by [`Font::strikes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrikeInfo {
    /// The nominal point size at 96 DPI.
    pub point_size: u16,
    /// The weight: 400 for regular, 700 for bold.
    pub weight: u16,
    /// The bitmap scale: 1 for 96 DPI, 2 for 192 DPI.
    pub scale: u8,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Font")
            .field("name", &self.strikes.first().map(|s| s.name.as_str()))
            .field(
                "strikes",
                &self
                    .strikes
                    .iter()
                    .map(|s| (s.point_size, s.weight, s.scale))
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

pub(crate) struct Strike {
    pub name: String,
    pub point_size: u16,
    pub height: u16,
    pub ascent: u16,
    pub weight: u16,
    pub scale: u8,
    bits: u8,
    glyphs: HashMap<char, Glyph>,
    data: Vec<u8>,
    kerning: HashMap<(char, char), i16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub advance: u16,
    pub left: i16,
    pub top: i16,
    pub width: u16,
    pub height: u16,
    offset: u32,
}

impl Font {
    /// Parses a `.bvf` font.
    pub fn from_bytes(bytes: &[u8]) -> Result<Font, Error> {
        let mut reader = Reader { bytes, position: 0 };
        if reader.take(4)? != MAGIC {
            return Err(invalid("not a bevel font (.bvf) file"));
        }
        let version = reader.u8()?;
        if version != VERSION_1 && version != VERSION_2 {
            return Err(invalid(format!("unsupported .bvf version {version}")));
        }
        let strike_count = reader.u8()?;
        let mut strikes = Vec::with_capacity(strike_count.into());
        for _ in 0..strike_count {
            strikes.push(reader.strike(version)?);
        }
        if strikes.is_empty() {
            return Err(invalid("the font has no sizes"));
        }
        Ok(Font {
            strikes: Arc::new(strikes),
        })
    }

    /// The typeface name.
    pub fn name(&self) -> &str {
        &self.strikes[0].name
    }

    /// The point sizes this font was drawn at, in file order.
    pub fn sizes(&self) -> impl Iterator<Item = u16> + '_ {
        self.strikes.iter().map(|strike| strike.point_size)
    }

    /// Every pre-drawn size, with its point size, weight and scale.
    pub fn strikes(&self) -> impl Iterator<Item = StrikeInfo> + '_ {
        self.strikes.iter().map(|strike| StrikeInfo {
            point_size: strike.point_size,
            weight: strike.weight,
            scale: strike.scale,
        })
    }

    /// The index of the strike that best matches `point_size`, `weight` and `scale`.
    ///
    /// Point size wins first, then weight, then scale. A font without a bold strike therefore
    /// selects its regular strike for bold text (the caller synthesizes the bold look), and a
    /// font without a 2× strike selects its 1× strike (the caller pixel-doubles it).
    pub(crate) fn strike_index(&self, point_size: u16, weight: u16, scale: u8) -> usize {
        self.strikes
            .iter()
            .enumerate()
            .min_by_key(|(_, strike)| {
                (
                    strike.point_size.abs_diff(point_size),
                    strike.weight.abs_diff(weight),
                    scale_rank(strike.scale, scale),
                )
            })
            .map_or(0, |(index, _)| index)
    }
}

/// Prefer the requested scale, then a 1× strike (which the caller pixel-doubles), then any.
fn scale_rank(strike: u8, requested: u8) -> u8 {
    if strike == requested {
        0
    } else if strike == 1 {
        1
    } else {
        2
    }
}

impl Strike {
    pub fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(&c)
    }

    /// The glyph for `c`, or a fallback (`?`, then space) when the font doesn't have it.
    pub fn glyph_or_fallback(&self, c: char) -> Option<(char, &Glyph)> {
        [c, '?', ' ']
            .into_iter()
            .find_map(|c| self.glyph(c).map(|glyph| (c, glyph)))
    }

    /// The kerning adjustment between `left` and `right`, in this strike's pixels.
    pub fn kerning(&self, left: char, right: char) -> i16 {
        self.kerning.get(&(left, right)).copied().unwrap_or(0)
    }

    /// Coverage (0–255) of the glyph's pixel at `x`, `y`.
    pub fn coverage(&self, glyph: &Glyph, x: u16, y: u16) -> u8 {
        if x >= glyph.width || y >= glyph.height {
            return 0;
        }
        let offset = glyph.offset as usize;
        match self.bits {
            1 => {
                let stride = usize::from(glyph.width).div_ceil(8);
                let byte = self.data[offset + usize::from(y) * stride + usize::from(x) / 8];
                if byte & (0x80 >> (x % 8)) != 0 {
                    0xff
                } else {
                    0
                }
            }
            _ => self.data[offset + usize::from(y) * usize::from(glyph.width) + usize::from(x)],
        }
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Font, message)
}

/// Rounds `value / scale`, the conversion from strike pixels to logical pixels.
fn logical(value: i32, scale: u8) -> i32 {
    let scale = i32::from(scale);
    if value >= 0 {
        (value + scale / 2) / scale
    } else {
        -((-value + scale / 2) / scale)
    }
}

impl Strike {
    /// The line height in logical pixels at 96 DPI.
    pub(crate) fn logical_height(&self) -> u16 {
        logical(i32::from(self.height), self.scale).max(0) as u16
    }

    /// The glyph advance in logical pixels at 96 DPI.
    pub(crate) fn logical_advance(&self, glyph: &Glyph) -> u16 {
        logical(i32::from(glyph.advance), self.scale).max(0) as u16
    }

    /// The kerning adjustment in logical pixels at 96 DPI.
    pub(crate) fn logical_kerning(&self, left: char, right: char) -> i16 {
        logical(i32::from(self.kerning(left, right)), self.scale)
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let end = self
            .position
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| invalid("the font file is truncated"))?;
        let slice = &self.bytes[self.position..end];
        self.position = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("2 bytes"),
        ))
    }

    fn i16(&mut self) -> Result<i16, Error> {
        Ok(i16::from_le_bytes(
            self.take(2)?.try_into().expect("2 bytes"),
        ))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn strike(&mut self, version: u8) -> Result<Strike, Error> {
        let name_len = self.u16()?;
        let name = std::str::from_utf8(self.take(name_len.into())?)
            .map_err(|_| invalid("the font name is not UTF-8"))?
            .to_owned();
        let point_size = self.u16()?;
        let height = self.u16()?;
        let ascent = self.u16()?;
        let bits = self.u8()?;
        if bits != 1 && bits != 8 {
            return Err(invalid(format!("unsupported bit depth {bits}")));
        }
        let (scale, weight) = if version >= VERSION_2 {
            let scale = self.u8()?;
            if scale != 1 && scale != 2 {
                return Err(invalid(format!("unsupported strike scale {scale}")));
            }
            let weight = self.u16()?;
            if weight == 0 {
                return Err(invalid("a strike weight cannot be zero"));
            }
            (scale, weight)
        } else {
            (1, 400)
        };
        let glyph_count = self.u32()?;
        let mut glyphs = HashMap::with_capacity(glyph_count.min(4096) as usize);
        for _ in 0..glyph_count {
            let codepoint = self.u32()?;
            let glyph = Glyph {
                advance: self.u16()?,
                left: self.i16()?,
                top: self.i16()?,
                width: self.u16()?,
                height: self.u16()?,
                offset: self.u32()?,
            };
            let c = char::from_u32(codepoint)
                .ok_or_else(|| invalid(format!("invalid code point {codepoint:#x}")))?;
            glyphs.insert(c, glyph);
        }
        let data_len = self.u32()?;
        let data = self.take(data_len as usize)?.to_vec();
        for glyph in glyphs.values() {
            let size = match bits {
                1 => usize::from(glyph.width).div_ceil(8) * usize::from(glyph.height),
                _ => usize::from(glyph.width) * usize::from(glyph.height),
            };
            if glyph.offset as usize + size > data.len() {
                return Err(invalid("a glyph bitmap lies outside the font data"));
            }
        }
        let mut kerning = HashMap::new();
        if version >= VERSION_2 {
            let count = self.u32()?;
            kerning.reserve(count.min(65536) as usize);
            for _ in 0..count {
                let left = char::from_u32(self.u32()?)
                    .ok_or_else(|| invalid("invalid left code point in the kerning table"))?;
                let right = char::from_u32(self.u32()?)
                    .ok_or_else(|| invalid("invalid right code point in the kerning table"))?;
                kerning.insert((left, right), self.i16()?);
            }
        }
        Ok(Strike {
            name,
            point_size,
            height,
            ascent,
            weight,
            scale,
            bits,
            glyphs,
            data,
            kerning,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A tiny 1-bit font with 'A' (2×2, diagonal) and ' ', for tests.
    pub(crate) fn tiny_font_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&[VERSION_1, 1]);
        let name = b"Tiny";
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        for value in [8u16, 4, 3] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(1);
        out.extend_from_slice(&2u32.to_le_bytes());
        for (c, advance, width, offset) in [('A', 3u16, 2u16, 0u32), (' ', 2, 0, 2)] {
            out.extend_from_slice(&(c as u32).to_le_bytes());
            out.extend_from_slice(&advance.to_le_bytes());
            out.extend_from_slice(&0i16.to_le_bytes());
            out.extend_from_slice(&1i16.to_le_bytes());
            out.extend_from_slice(&width.to_le_bytes());
            out.extend_from_slice(&(if width > 0 { 2u16 } else { 0 }).to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
        }
        let data = [0b1000_0000u8, 0b0100_0000];
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out
    }

    /// One glyph in [`TestStrike`].
    struct TestGlyph {
        c: char,
        advance: u16,
        left: i16,
        top: i16,
        width: u16,
        height: u16,
        coverage: Vec<u8>,
    }

    /// One strike in [`v2_font_bytes`].
    pub(crate) struct TestStrike {
        pub name: &'static str,
        pub point_size: u16,
        pub height: u16,
        pub ascent: u16,
        pub bits: u8,
        pub scale: u8,
        pub weight: u16,
        glyphs: Vec<TestGlyph>,
        kerning: Vec<(char, char, i16)>,
    }

    impl TestStrike {
        pub fn new(point_size: u16, scale: u8, weight: u16, height: u16, ascent: u16) -> Self {
            Self {
                name: "Test",
                point_size,
                height,
                ascent,
                bits: 8,
                scale,
                weight,
                glyphs: Vec::new(),
                kerning: Vec::new(),
            }
        }

        /// Adds a glyph whose coverage is `width * height` bytes, row-major.
        #[allow(clippy::too_many_arguments)]
        pub fn bitmap(
            mut self,
            c: char,
            advance: u16,
            left: i16,
            top: i16,
            width: u16,
            height: u16,
            coverage: &[u8],
        ) -> Self {
            assert_eq!(coverage.len(), usize::from(width) * usize::from(height));
            self.glyphs.push(TestGlyph {
                c,
                advance,
                left,
                top,
                width,
                height,
                coverage: coverage.to_vec(),
            });
            self
        }

        pub fn kern(mut self, left: char, right: char, amount: i16) -> Self {
            self.kerning.push((left, right, amount));
            self
        }
    }

    /// Builds a version-2 `.bvf` from test strikes, independently of fontgen's writer.
    pub(crate) fn v2_font_bytes(strikes: &[TestStrike]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&[VERSION_2, strikes.len() as u8]);
        for strike in strikes {
            let name = strike.name.as_bytes();
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(name);
            for value in [strike.point_size, strike.height, strike.ascent] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.push(strike.bits);
            out.push(strike.scale);
            out.extend_from_slice(&strike.weight.to_le_bytes());
            out.extend_from_slice(&(strike.glyphs.len() as u32).to_le_bytes());
            let mut data = Vec::new();
            for glyph in &strike.glyphs {
                let offset = data.len() as u32;
                if strike.bits == 1 {
                    for y in 0..usize::from(glyph.height) {
                        for x in (0..usize::from(glyph.width)).step_by(8) {
                            let mut byte = 0u8;
                            for bit in 0..8 {
                                let px = x + bit;
                                if px < usize::from(glyph.width) {
                                    let coverage =
                                        glyph.coverage[y * usize::from(glyph.width) + px];
                                    byte |= u8::from(coverage != 0) << (7 - bit);
                                }
                            }
                            data.push(byte);
                        }
                    }
                } else {
                    data.extend_from_slice(&glyph.coverage);
                }
                out.extend_from_slice(&(glyph.c as u32).to_le_bytes());
                out.extend_from_slice(&glyph.advance.to_le_bytes());
                out.extend_from_slice(&glyph.left.to_le_bytes());
                out.extend_from_slice(&glyph.top.to_le_bytes());
                out.extend_from_slice(&glyph.width.to_le_bytes());
                out.extend_from_slice(&glyph.height.to_le_bytes());
                out.extend_from_slice(&offset.to_le_bytes());
            }
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&data);
            out.extend_from_slice(&(strike.kerning.len() as u32).to_le_bytes());
            for (left, right, amount) in &strike.kerning {
                out.extend_from_slice(&(*left as u32).to_le_bytes());
                out.extend_from_slice(&(*right as u32).to_le_bytes());
                out.extend_from_slice(&amount.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn parses_a_font() {
        let font = Font::from_bytes(&tiny_font_bytes()).unwrap();
        assert_eq!(font.name(), "Tiny");
        assert_eq!(font.sizes().collect::<Vec<_>>(), [8]);
        assert_eq!(
            font.strikes().collect::<Vec<_>>(),
            [StrikeInfo {
                point_size: 8,
                weight: 400,
                scale: 1
            }]
        );
        let strike = &font.strikes[0];
        let glyph = *strike.glyph('A').unwrap();
        assert_eq!((glyph.advance, glyph.width, glyph.height), (3, 2, 2));
        assert_eq!(strike.coverage(&glyph, 0, 0), 0xff);
        assert_eq!(strike.coverage(&glyph, 1, 0), 0);
        assert_eq!(strike.coverage(&glyph, 1, 1), 0xff);
        assert_eq!(strike.glyph_or_fallback('Z').map(|(c, _)| c), Some(' '));
        assert_eq!(strike.kerning('A', 'A'), 0);
    }

    #[test]
    fn parses_version_two_strikes() {
        let bytes = v2_font_bytes(&[
            TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 0, 1, 2, 2, &[255, 0, 0, 255]),
            TestStrike::new(8, 2, 700, 8, 6).bitmap('A', 6, 1, 2, 4, 2, &[128; 8]),
        ]);
        let font = Font::from_bytes(&bytes).unwrap();
        assert_eq!(
            font.strikes().collect::<Vec<_>>(),
            [
                StrikeInfo {
                    point_size: 8,
                    weight: 400,
                    scale: 1
                },
                StrikeInfo {
                    point_size: 8,
                    weight: 700,
                    scale: 2
                }
            ]
        );
        let regular = &font.strikes[0];
        assert_eq!(regular.coverage(regular.glyph('A').unwrap(), 0, 0), 255);
        let bold = &font.strikes[1];
        assert_eq!(bold.scale, 2);
        assert_eq!(bold.weight, 700);
        assert_eq!(bold.coverage(bold.glyph('A').unwrap(), 1, 0), 128);
        // A scale-2 strike reports logical measurements at 96 DPI.
        assert_eq!(bold.logical_height(), 4);
        assert_eq!(bold.logical_advance(bold.glyph('A').unwrap()), 3);
    }

    #[test]
    fn selects_by_size_weight_and_scale() {
        let font = Font::from_bytes(&v2_font_bytes(&[
            TestStrike::new(8, 1, 400, 4, 3),
            TestStrike::new(8, 1, 700, 4, 3),
            TestStrike::new(8, 2, 400, 8, 6),
            TestStrike::new(9, 1, 400, 5, 4),
        ]))
        .unwrap();
        assert_eq!(font.strike_index(8, 400, 1), 0);
        assert_eq!(font.strike_index(8, 700, 1), 1);
        assert_eq!(font.strike_index(8, 400, 2), 2);
        assert_eq!(font.strike_index(9, 400, 1), 3);
        // No bold strike at 9 pt: the regular 9 pt strike is chosen for synthesis.
        assert_eq!(font.strike_index(9, 700, 1), 3);
    }

    #[test]
    fn reads_kerning() {
        let font = Font::from_bytes(&v2_font_bytes(&[
            TestStrike::new(8, 1, 400, 4, 3).kern('A', 'V', -1)
        ]))
        .unwrap();
        let strike = &font.strikes[0];
        assert_eq!(strike.kerning('A', 'V'), -1);
        assert_eq!(strike.kerning('V', 'A'), 0);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Font::from_bytes(b"nope").is_err());
        let bytes = tiny_font_bytes();
        assert!(Font::from_bytes(&bytes[..bytes.len() - 1]).is_err());

        let mut bad_scale = v2_font_bytes(&[TestStrike::new(8, 1, 400, 4, 3)]);
        // magic, version, count, name_len, name, point_size, height, ascent, bits, scale
        let scale_at = 4 + 1 + 1 + 2 + 4 + 2 + 2 + 2 + 1;
        bad_scale[scale_at] = 3;
        assert!(Font::from_bytes(&bad_scale).is_err());

        let bad_weight = v2_font_bytes(&[TestStrike::new(8, 1, 0, 4, 3)]);
        assert!(Font::from_bytes(&bad_weight).is_err());

        let good = v2_font_bytes(&[TestStrike::new(8, 1, 400, 4, 3).kern('A', 'V', -1)]);
        assert!(Font::from_bytes(&good[..good.len() - 1]).is_err());
    }

    #[test]
    fn version_one_asset_is_unchanged() {
        // Hash of the strike sizes, glyph metrics and every coverage byte in
        // `assets/fonts/wine-ms-sans-serif.bvf`, recorded with the version-1 reader before
        // version 2 was added. The test proves the old asset parses byte for byte as before.
        let bytes = include_bytes!("../../../../assets/fonts/wine-ms-sans-serif.bvf");
        let font = Font::from_bytes(bytes).unwrap();
        assert_eq!(font.name(), "MS Sans Serif");
        assert_eq!(font.sizes().collect::<Vec<_>>(), [8, 10, 12]);
        assert!(font.strikes().all(|s| s.scale == 1 && s.weight == 400));
        let eight = &font.strikes[0];
        assert_eq!((eight.height, eight.ascent), (13, 11));
        for (c, advance) in [('A', 7), ('a', 6), ('g', 6), ('W', 11), ('m', 8), (' ', 3)] {
            assert_eq!(eight.glyph(c).unwrap().advance, advance, "{c:?}");
        }
        let mut hash = 0xcbf29ce484222325u64;
        let mut feed = |b: u8| {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x100000001b3);
        };
        for strike in font.strikes.iter() {
            for b in strike.point_size.to_le_bytes() {
                feed(b);
            }
            for b in strike.height.to_le_bytes() {
                feed(b);
            }
            for b in strike.ascent.to_le_bytes() {
                feed(b);
            }
            feed(strike.bits);
            let mut glyphs: Vec<_> = strike.glyphs.iter().collect();
            glyphs.sort_by_key(|(c, _)| **c);
            for (c, glyph) in glyphs {
                for b in (*c as u32).to_le_bytes() {
                    feed(b);
                }
                for b in glyph.advance.to_le_bytes() {
                    feed(b);
                }
                for b in glyph.left.to_le_bytes() {
                    feed(b);
                }
                for b in glyph.top.to_le_bytes() {
                    feed(b);
                }
                for b in glyph.width.to_le_bytes() {
                    feed(b);
                }
                for b in glyph.height.to_le_bytes() {
                    feed(b);
                }
                for y in 0..glyph.height {
                    for x in 0..glyph.width {
                        feed(strike.coverage(glyph, x, y));
                    }
                }
            }
        }
        assert_eq!(hash, 0x8d5d687256f7468f);
    }
}
