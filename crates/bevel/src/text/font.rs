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

#[derive(Clone)]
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

    /// Adds small fallback glyphs for common symbols a Latin-1 face did not
    /// include, currently the right arrow `→` (U+2192). Parsed fonts keep the
    /// file's exact glyph set until this opt-in is applied.
    pub fn with_fallback_symbols(mut self) -> Self {
        let strikes = Arc::make_mut(&mut self.strikes);
        for strike in strikes.iter_mut() {
            strike.add_missing_symbols();
        }
        self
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

    /// A stable identity for the glyph cache. Two `Font` values parsed separately have
    /// different ids; clones of one share it, as they share the strike data.
    pub(crate) fn cache_id(&self) -> usize {
        Arc::as_ptr(&self.strikes) as *const u8 as usize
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

    /// Adds a small right-arrow glyph when a Latin-1 face has no U+2192
    /// (`→`), so plain text such as a before/after preview does not fall back
    /// to `?`.
    fn add_missing_symbols(&mut self) {
        if self.glyphs.contains_key(&'\u{2192}') {
            return;
        }
        let h = ((i32::from(self.height) / 2) - 1).clamp(3, 9);
        let w = h + 2;
        let cy = h / 2;
        let offset = self.data.len() as u32;
        let stride = if self.bits == 1 {
            (w as usize).div_ceil(8)
        } else {
            w as usize
        };
        for y in 0..h {
            let dy = (y - cy).abs();
            let x_start = if y == cy { 0 } else { (w - 1 - dy).max(0) };
            let mut row = vec![0u8; stride];
            for x in x_start..w {
                if self.bits == 1 {
                    row[x as usize / 8] |= 0x80 >> (x % 8);
                } else {
                    row[x as usize] = 0xff;
                }
            }
            self.data.extend_from_slice(&row);
        }
        let top = ((i32::from(self.height) - h) / 2).max(0) as i16;
        self.glyphs.insert(
            '\u{2192}',
            Glyph {
                advance: (w + 1) as u16,
                left: 0,
                top,
                width: w as u16,
                height: h as u16,
                offset,
            },
        );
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

        /// Builds a 1-bit strike when `bits` is 1; coverage values are thresholded. The
        /// default is 8-bit coverage.
        pub fn bits(mut self, bits: u8) -> Self {
            self.bits = bits;
            self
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
    fn fallback_symbols_add_right_arrow_glyph() {
        let font = Font::from_bytes(&tiny_font_bytes()).unwrap();
        assert!(font.strikes[0].glyph('\u{2192}').is_none());
        let font = font.with_fallback_symbols();
        let strike = &font.strikes[0];
        let glyph = *strike.glyph('\u{2192}').expect("arrow glyph added");
        assert!(glyph.width > 0 && glyph.height > 0);
        assert!(
            (0..glyph.height).any(|y| (0..glyph.width).any(|x| strike.coverage(&glyph, x, y) != 0))
        );
        assert_eq!(
            strike.glyph_or_fallback('\u{2192}').map(|(c, _)| c),
            Some('\u{2192}')
        );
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

    /// The advances of `text` at 96 DPI (the same sum [`measure`](crate::text::measure)
    /// uses), including kerning.
    #[cfg(bevel_repo_tests)]
    fn advance_width(strike: &Strike, text: &str) -> u16 {
        let mut width = 0;
        let mut previous = None;
        for c in text.chars() {
            if let Some(previous) = previous {
                width += strike.logical_kerning(previous, c);
            }
            let glyph = strike.glyph(c).unwrap();
            width += strike.logical_advance(glyph) as i16;
            previous = Some(c);
        }
        width.max(0) as u16
    }

    /// The height of a glyph's ink box in strike pixels, for checking cap and x-height.
    #[cfg(bevel_repo_tests)]
    fn ink_height(strike: &Strike, c: char) -> u16 {
        let glyph = strike.glyph(c).unwrap();
        let mut top = u16::MAX;
        let mut bottom = 0;
        for y in 0..glyph.height {
            for x in 0..glyph.width {
                if strike.coverage(glyph, x, y) != 0 {
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
        }
        bottom - top + 1
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn xp_sans_asset_matches_the_xp_measurements() {
        // Droid Sans regular + bold, 11 px (8 pt) and 22 px at 1× and 2×, hinted and
        // thresholded to 1 bit. See assets/fonts/README.md for the provenance.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel XP Sans");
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
                    scale: 1
                },
                StrikeInfo {
                    point_size: 8,
                    weight: 400,
                    scale: 2
                },
                StrikeInfo {
                    point_size: 8,
                    weight: 700,
                    scale: 2
                }
            ]
        );
        for strike in font.strikes.iter() {
            assert_eq!(strike.bits, 1);
        }
        let (regular, bold) = (&font.strikes[0], &font.strikes[1]);
        assert_eq!((regular.height, regular.ascent), (13, 11));
        assert_eq!((bold.height, bold.ascent), (13, 11));
        assert_eq!(regular.glyphs.len(), 560); // WGL4 subset (90 characters missing)
        assert_eq!(bold.glyphs.len(), 560);
        assert_eq!(regular.logical_height(), 13);
        assert_eq!(ink_height(regular, 'H'), 8); // XP Tahoma cap height
        assert_eq!(ink_height(regular, 'x'), 6); // XP Tahoma x-height
        assert_eq!(ink_height(bold, 'H'), 8);
        // The strikes are top-down: `L`'s stem is on the left and its foot along the bottom.
        let l = regular.glyph('L').unwrap();
        assert_ne!(regular.coverage(l, 0, 0), 0);
        assert_eq!(regular.coverage(l, l.width - 1, 0), 0);
        assert_ne!(regular.coverage(l, l.width - 1, l.height - 1), 0);
        for (text, width) in [
            ("File", 15),
            ("Edit", 18),
            ("Format", 35),
            ("View", 23),
            ("Help", 22),
        ] {
            assert_eq!(advance_width(regular, text), width, "{text}");
        }
        assert_eq!(advance_width(bold, "File"), 18);
        assert_eq!(advance_width(bold, "Format"), 39);
        // The 2× strike is exactly double the 1× strike's metrics, not rounded 8 pt at
        // 192 DPI (which would be 21 px).
        let (wide, wide_bold) = (&font.strikes[2], &font.strikes[3]);
        assert_eq!((wide.height, wide.ascent), (26, 21));
        assert_eq!((wide_bold.height, wide_bold.ascent), (26, 21));
        assert_eq!(wide.logical_height(), 13);
        // The mono hinter rounds advances independently at each ppem, so only the raw ppem
        // is exactly doubled; each 2× advance is larger than its 1× counterpart.
        assert!(wide.glyph('F').unwrap().advance > regular.glyph('F').unwrap().advance);
        // Every coverage byte is one of the two mono values.
        for strike in [regular, bold] {
            for glyph in strike.glyphs.values() {
                for y in 0..glyph.height {
                    for x in 0..glyph.width {
                        assert!(matches!(strike.coverage(glyph, x, y), 0 | 255));
                    }
                }
            }
        }
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn ui_sans_asset_is_eight_bit_coverage() {
        // Selawik regular + bold, 12 px (9 pt) and 24 px at 1× and 2×.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel UI Sans");
        assert_eq!(font.strikes().count(), 4);
        assert!(font.strikes().all(|strike| {
            strike.point_size == 9
                && strike.scale <= 2
                && (strike.weight == 400 || strike.weight == 700)
        }));
        let (regular, bold) = (&font.strikes[0], &font.strikes[1]);
        assert_eq!((regular.height, regular.ascent, regular.bits), (16, 13, 8));
        assert_eq!((bold.height, bold.ascent), (16, 13));
        assert_eq!(regular.glyphs.len(), 324); // WGL4 subset (326 characters missing)
        assert_eq!(bold.glyphs.len(), 324);
        for (text, width) in [
            ("File", 18),
            ("Edit", 20),
            ("Format", 37),
            ("View", 25),
            ("Help", 25),
        ] {
            assert_eq!(advance_width(regular, text), width, "{text}");
        }
        let (wide, wide_bold) = (&font.strikes[2], &font.strikes[3]);
        assert_eq!((wide.height, wide.ascent), (32, 26));
        assert_eq!((wide_bold.height, wide_bold.ascent), (32, 26));
        assert!(wide.glyph('F').unwrap().advance > regular.glyph('F').unwrap().advance);
        assert!(wide_bold.glyph('F').unwrap().advance > bold.glyph('F').unwrap().advance);
        // Vista smooths text, so the strike keeps intermediate coverage; a glyph with no
        // antialiased edge would mean the conversion silently thresholded.
        let glyph = regular.glyph('e').unwrap();
        assert!((0..glyph.height).any(|y| {
            (0..glyph.width).any(|x| matches!(regular.coverage(glyph, x, y), 1..=254))
        }));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn vista_ui_sans_asset_is_eight_bit_tahoma_metrics() {
        // Droid Sans regular + bold, 11 px (8 pt) and 22 px at 1× and 2×, 8-bit coverage.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel Vista UI Sans");
        assert_eq!(font.strikes().count(), 4);
        assert!(font.strikes().all(|strike| {
            strike.point_size == 8
                && strike.scale <= 2
                && (strike.weight == 400 || strike.weight == 700)
        }));
        let (regular, bold) = (&font.strikes[0], &font.strikes[1]);
        assert_eq!((regular.height, regular.ascent, regular.bits), (13, 11, 8));
        assert_eq!((bold.height, bold.ascent), (13, 11));
        assert_eq!(regular.glyphs.len(), 560); // WGL4 subset (90 characters missing)
        assert_eq!(bold.glyphs.len(), 560);
        for (text, width) in [
            ("File", 17),
            ("Edit", 19),
            ("Format", 35),
            ("View", 23),
            ("Help", 23),
        ] {
            assert_eq!(advance_width(regular, text), width, "{text}");
        }
        let (wide, wide_bold) = (&font.strikes[2], &font.strikes[3]);
        assert_eq!((wide.height, wide.ascent), (26, 21));
        assert_eq!((wide_bold.height, wide_bold.ascent), (26, 21));
        let glyph = regular.glyph('e').unwrap();
        assert!((0..glyph.height).any(|y| {
            (0..glyph.width).any(|x| matches!(regular.coverage(glyph, x, y), 1..=254))
        }));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn caption_sans_asset_is_bold_eight_bit_coverage() {
        // Fira Sans Bold, 13 px (10 pt) and 26 px at 1× and 2×.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel Caption Sans");
        assert_eq!(
            font.strikes().collect::<Vec<_>>(),
            [
                StrikeInfo {
                    point_size: 10,
                    weight: 700,
                    scale: 1
                },
                StrikeInfo {
                    point_size: 10,
                    weight: 700,
                    scale: 2
                }
            ]
        );
        let (regular, wide) = (&font.strikes[0], &font.strikes[1]);
        assert_eq!((regular.height, regular.ascent, regular.bits), (16, 13, 8));
        assert_eq!((wide.height, wide.ascent), (32, 25));
        assert_eq!(regular.glyphs.len(), 556); // WGL4 subset (94 characters missing)
        for (text, width) in [
            ("File", 21),
            ("Edit", 24),
            ("Format", 42),
            ("View", 28),
            ("Help", 28),
        ] {
            assert_eq!(advance_width(regular, text), width, "{text}");
        }
        assert!(wide.glyph('F').unwrap().advance > regular.glyph('F').unwrap().advance);
        let glyph = regular.glyph('e').unwrap();
        assert!((0..glyph.height).any(|y| {
            (0..glyph.width).any(|x| matches!(regular.coverage(glyph, x, y), 1..=254))
        }));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn mono_asset_is_courier_new_metrics() {
        // Cousine regular + bold, 8 and 10 pt at 1× and 2×, hinted and thresholded to 1 bit.
        // Cousine is metric-compatible with Courier New: 0.6 em advance, 1.133 em line.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-mono.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel Mono");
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
                    scale: 1
                },
                StrikeInfo {
                    point_size: 8,
                    weight: 400,
                    scale: 2
                },
                StrikeInfo {
                    point_size: 8,
                    weight: 700,
                    scale: 2
                },
                StrikeInfo {
                    point_size: 10,
                    weight: 400,
                    scale: 1
                },
                StrikeInfo {
                    point_size: 10,
                    weight: 700,
                    scale: 1
                },
                StrikeInfo {
                    point_size: 10,
                    weight: 400,
                    scale: 2
                },
                StrikeInfo {
                    point_size: 10,
                    weight: 700,
                    scale: 2
                }
            ]
        );
        for strike in font.strikes.iter() {
            assert_eq!(strike.bits, 1);
            assert_eq!(strike.glyphs.len(), 650); // the full WGL4 set
            // Fixed pitch: every glyph advances by the same width.
            let advance = strike.glyph(' ').unwrap().advance;
            assert!(
                strike.glyphs.values().all(|glyph| glyph.advance == advance),
                "{}pt x{} {} is not fixed pitch",
                strike.point_size,
                strike.scale,
                strike.weight
            );
        }
        // 10 pt is Courier New's 8 px cell at 96 DPI; the capture's Lucida Console also
        // advances 8 px (XP Notepad's line pitch is 13 px, this face's is 15).
        let (regular, bold) = (&font.strikes[4], &font.strikes[5]);
        assert_eq!(
            (regular.glyphs[&' '].advance, regular.height, regular.ascent),
            (8, 15, 11)
        );
        assert_eq!(
            (bold.glyphs[&' '].advance, bold.height, bold.ascent),
            (8, 15, 11)
        );
        assert_eq!(regular.logical_height(), 15);
        assert_eq!(ink_height(regular, 'H'), 9); // Courier New's 0.66 em cap at 13 px
        assert_eq!(ink_height(regular, 'x'), 7);
        assert_eq!(advance_width(regular, "The quick brown fox."), 160);
        // 8 pt is 7 px advance and a 13 px cell.
        let eight = &font.strikes[0];
        assert_eq!(
            (eight.glyphs[&' '].advance, eight.height, eight.ascent),
            (7, 13, 10)
        );
        assert_eq!(ink_height(eight, 'H'), 7);
        assert_eq!(ink_height(eight, 'x'), 6);
        // The 2× strikes are drawn at twice the ppem, so dividing by two rounds back to the
        // same logical height and advance as the 1× strikes.
        let wide = &font.strikes[6];
        assert_eq!(
            (wide.glyphs[&' '].advance, wide.height, wide.ascent),
            (16, 30, 22)
        );
        assert_eq!(wide.logical_height(), 15);
        assert_eq!(wide.logical_advance(&wide.glyphs[&'A']), 8);
        // Kerning is off: monospace layout must not move a fixed cell.
        assert_eq!(regular.kerning('A', 'V'), 0);
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn mono_smooth_asset_is_eight_bit_coverage() {
        // The same Cousine strikes with hinted 8-bit coverage for Vista's smoothed text.
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-mono-smooth.bvf"
        ))
        .unwrap();
        assert_eq!(font.name(), "bevel Mono Smooth");
        assert_eq!(font.strikes().count(), 8);
        let regular = &font.strikes[4];
        assert_eq!((regular.height, regular.ascent, regular.bits), (15, 11, 8));
        assert_eq!(regular.glyphs[&' '].advance, 8);
        assert_eq!(ink_height(regular, 'H'), 9);
        assert_eq!(ink_height(regular, 'x'), 7);
        // Smoothed strikes keep intermediate coverage.
        let glyph = regular.glyph('e').unwrap();
        assert!((0..glyph.height).any(|y| {
            (0..glyph.width).any(|x| matches!(regular.coverage(glyph, x, y), 1..=254))
        }));
        assert!(font.strikes.iter().all(|strike| strike.bits == 8));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn classic_sans_one_x_advances_match_the_wine_ms_sans_serif_table() {
        // Source: the 8 pt regular advances of the metric-compatible Wine MS Sans Serif
        // face (`assets/fonts/wine-ms-sans-serif.bvf`, measured with `font-widths.py`),
        // for every character both faces have. Plain numbers checked in so the test does
        // not depend on the LGPL Wine face; bold is regular + 1, as Windows derives it.
        const WINE_8PT_ADVANCES: &[(char, u16)] = &[
            (' ', 3),
            ('!', 3),
            ('"', 5),
            ('#', 7),
            ('$', 6),
            ('%', 8),
            ('&', 6),
            ('\'', 2),
            ('(', 3),
            (')', 3),
            ('*', 4),
            ('+', 6),
            (',', 3),
            ('-', 3),
            ('.', 3),
            ('/', 5),
            ('0', 6),
            ('1', 6),
            ('2', 6),
            ('3', 6),
            ('4', 6),
            ('5', 6),
            ('6', 6),
            ('7', 6),
            ('8', 6),
            ('9', 6),
            (':', 3),
            (';', 3),
            ('<', 6),
            ('=', 6),
            ('>', 6),
            ('?', 6),
            ('@', 11),
            ('A', 7),
            ('B', 7),
            ('C', 7),
            ('D', 8),
            ('E', 7),
            ('F', 6),
            ('G', 8),
            ('H', 8),
            ('I', 3),
            ('J', 5),
            ('K', 7),
            ('L', 6),
            ('M', 9),
            ('N', 8),
            ('O', 8),
            ('P', 7),
            ('Q', 8),
            ('R', 8),
            ('S', 7),
            ('T', 7),
            ('U', 8),
            ('V', 7),
            ('W', 11),
            ('X', 7),
            ('Y', 7),
            ('Z', 7),
            ('[', 3),
            ('\\', 5),
            (']', 3),
            ('^', 6),
            ('_', 6),
            ('`', 3),
            ('a', 6),
            ('b', 6),
            ('c', 6),
            ('d', 6),
            ('e', 6),
            ('f', 3),
            ('g', 6),
            ('h', 6),
            ('i', 2),
            ('j', 2),
            ('k', 6),
            ('l', 2),
            ('m', 8),
            ('n', 6),
            ('o', 6),
            ('p', 6),
            ('q', 6),
            ('r', 3),
            ('s', 5),
            ('t', 3),
            ('u', 6),
            ('v', 6),
            ('w', 8),
            ('x', 5),
            ('y', 5),
            ('z', 5),
            ('{', 4),
            ('|', 2),
            ('}', 4),
            ('~', 7),
            ('\u{a0}', 3),
            ('¡', 3),
            ('¢', 6),
            ('£', 6),
            ('¤', 6),
            ('¥', 6),
            ('¦', 2),
            ('§', 6),
            ('¨', 3),
            ('©', 9),
            ('ª', 4),
            ('«', 6),
            ('¬', 6),
            ('\u{ad}', 3),
            ('®', 8),
            ('¯', 6),
            ('°', 4),
            ('±', 6),
            ('²', 3),
            ('³', 3),
            ('´', 3),
            ('µ', 6),
            ('¶', 6),
            ('·', 3),
            ('¸', 3),
            ('¹', 3),
            ('º', 4),
            ('»', 6),
            ('¼', 8),
            ('½', 8),
            ('¾', 8),
            ('¿', 6),
            ('À', 7),
            ('Á', 7),
            ('Â', 7),
            ('Ã', 7),
            ('Ä', 7),
            ('Å', 7),
            ('Æ', 10),
            ('Ç', 7),
            ('È', 7),
            ('É', 7),
            ('Ê', 7),
            ('Ë', 7),
            ('Ì', 3),
            ('Í', 3),
            ('Î', 3),
            ('Ï', 3),
            ('Ð', 8),
            ('Ñ', 8),
            ('Ò', 8),
            ('Ó', 8),
            ('Ô', 8),
            ('Õ', 8),
            ('Ö', 8),
            ('×', 6),
            ('Ø', 8),
            ('Ù', 8),
            ('Ú', 8),
            ('Û', 8),
            ('Ü', 8),
            ('Ý', 7),
            ('Þ', 7),
            ('ß', 6),
            ('à', 6),
            ('á', 6),
            ('â', 6),
            ('ã', 6),
            ('ä', 6),
            ('å', 6),
            ('æ', 10),
            ('ç', 6),
            ('è', 6),
            ('é', 6),
            ('ê', 6),
            ('ë', 6),
            ('ì', 2),
            ('í', 4),
            ('î', 4),
            ('ï', 4),
            ('ð', 6),
            ('ñ', 6),
            ('ò', 6),
            ('ó', 6),
            ('ô', 6),
            ('õ', 6),
            ('ö', 6),
            ('÷', 6),
            ('ø', 6),
            ('ù', 6),
            ('ú', 6),
            ('û', 6),
            ('ü', 6),
            ('ý', 5),
            ('þ', 6),
            ('ÿ', 5),
            ('Œ', 10),
            ('œ', 10),
            ('Š', 7),
            ('š', 5),
            ('Ÿ', 7),
            ('Ž', 7),
            ('ž', 5),
            ('ƒ', 3),
            ('ˆ', 3),
            ('–', 5),
            ('—', 6),
            ('‘', 3),
            ('’', 3),
            ('‚', 3),
            ('“', 4),
            ('”', 4),
            ('„', 5),
            ('†', 5),
            ('‡', 5),
            ('•', 6),
            ('…', 6),
            ('‰', 11),
            ('‹', 6),
            ('›', 6),
            ('€', 6),
            ('™', 9),
        ];
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf"
        ))
        .unwrap();
        let regular = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 400 && strike.scale == 1)
            .expect("the 8 pt 1x regular strike");
        let bold = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 700 && strike.scale == 1)
            .expect("the 8 pt 1x bold strike");
        assert_eq!(WINE_8PT_ADVANCES.len(), 217, "every shared character");
        for &(c, advance) in WINE_8PT_ADVANCES {
            let glyph = regular
                .glyphs
                .get(&c)
                .unwrap_or_else(|| panic!("regular {c:?}"));
            assert_eq!(glyph.advance, advance, "regular {c:?} advance");
            let glyph = bold.glyphs.get(&c).unwrap_or_else(|| panic!("bold {c:?}"));
            assert_eq!(glyph.advance, advance + 1, "bold {c:?} advance");
        }
        // The sums of twenty typical captions equal the original's (regular, and bold is
        // regular + 1 per character).
        for (text, width) in [
            ("Object Inspector", 78),
            ("Project Manager", 78),
            ("Code Explorer", 66),
            ("Windows Standard", 90),
            ("The quick brown fox jumps over the lazy dog", 211),
            ("Properties", 47),
            ("Cancel", 33),
            ("Local Variables", 72),
            ("Display Properties", 84),
            ("Format", 32),
            ("View", 23),
            ("Help", 22),
            ("File", 16),
            ("Edit", 18),
            ("OK", 15),
            ("Unknown", 46),
            ("Component Palette", 90),
            ("Breakpoints and Watch", 112),
            ("Call Stack", 48),
            ("Memory Dump", 68),
        ] {
            assert_eq!(advance_width(regular, text), width, "{text}");
            assert_eq!(
                advance_width(bold, text),
                width + text.chars().count() as u16,
                "bold {text}"
            );
        }
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn classic_sans_one_x_has_one_column_bearings_spaces_and_accent_dots() {
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf"
        ))
        .unwrap();
        let regular = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 400 && strike.scale == 1)
            .expect("the 8 pt 1x regular strike");
        let bold = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 700 && strike.scale == 1)
            .expect("the 8 pt 1x bold strike");
        let letters: Vec<char> = ('A'..='Z').chain('a'..='z').collect();
        let extent = |strike: &Strike, glyph: &Glyph| {
            let mut min_x = u16::MAX;
            let mut max_x = 0;
            for y in 0..glyph.height {
                for x in 0..glyph.width {
                    if strike.coverage(glyph, x, y) != 0 {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                    }
                }
            }
            assert!(min_x != u16::MAX, "glyph has ink");
            (min_x, max_x)
        };
        for (label, strike) in [("regular", regular), ("bold", bold)] {
            println!("Classic Sans 8 pt 1x {label} bearings (left/right, advance):");
            let mut row = String::new();
            for &c in &letters {
                let glyph = strike.glyphs.get(&c).expect("ASCII letter glyph");
                let (min_x, max_x) = extent(strike, glyph);
                let left = i32::from(glyph.left) + i32::from(min_x);
                let right =
                    i32::from(glyph.advance) - (i32::from(glyph.left) + i32::from(max_x) + 1);
                row.push_str(&format!("{c}:{left}/{right}/{}|", glyph.advance));
                if row.len() > 70 {
                    println!("  {row}");
                    row.clear();
                }
                assert!(
                    (0..=1).contains(&left),
                    "{label} {c}: left bearing {left} is 0 or 1"
                );
                assert!(
                    (0..=1).contains(&right),
                    "{label} {c}: right bearing {right} is the rest"
                );
            }
            if !row.is_empty() {
                println!("  {row}");
            }
            let space = strike.glyphs[&' '].advance;
            let nbsp = strike.glyphs[&'\u{a0}'].advance;
            assert_eq!(
                space,
                if label == "regular" { 3 } else { 4 },
                "{label} space"
            );
            assert_eq!(nbsp, if label == "regular" { 3 } else { 4 }, "{label} nbsp");
            for &c in &['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü', 'ï', 'Ï'] {
                let glyph = strike.glyphs.get(&c).unwrap();
                let row = (0..glyph.height)
                    .find(|y| (0..glyph.width).any(|x| strike.coverage(glyph, x, *y) != 0))
                    .expect("accent row");
                let ink: Vec<u32> = (0..glyph.width)
                    .filter(|x| strike.coverage(glyph, *x, row) != 0)
                    .map(u32::from)
                    .collect();
                assert!(ink.len() >= 2, "{label} {c}: two accent dots");
                assert!(
                    ink.windows(2).any(|pair| pair[0] + 1 < pair[1]),
                    "{label} {c}: accent dots do not run together ({ink:?})"
                );
            }
        }
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn classic_sans_one_x_pair_gaps_match_wine_within_one_column() {
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf"
        ))
        .unwrap();
        let wine_font = Font::from_bytes(include_bytes!(
            "../../../../assets/fonts/wine-ms-sans-serif.bvf"
        ))
        .unwrap();
        let wine = wine_font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 400 && strike.scale == 1)
            .expect("the 8 pt Wine face");
        let regular = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 400 && strike.scale == 1)
            .expect("the 8 pt 1x regular strike");
        let bold = font
            .strikes
            .iter()
            .find(|strike| strike.point_size == 8 && strike.weight == 700 && strike.scale == 1)
            .expect("the 8 pt 1x bold strike");
        let letters: Vec<char> = ('A'..='Z').chain('a'..='z').collect();
        let gap = |strike: &Strike, first: char, second: char| {
            let first_glyph = &strike.glyphs[&first];
            let second_glyph = &strike.glyphs[&second];
            let first_right = i32::from(first_glyph.left)
                + i32::from(
                    (0..first_glyph.width)
                        .rev()
                        .find(|x| {
                            (0..first_glyph.height)
                                .any(|y| strike.coverage(first_glyph, *x, y) != 0)
                        })
                        .expect("first ink"),
                );
            let second_left = i32::from(second_glyph.left)
                + i32::from(
                    (0..second_glyph.width)
                        .find(|x| {
                            (0..second_glyph.height)
                                .any(|y| strike.coverage(second_glyph, *x, y) != 0)
                        })
                        .expect("second ink"),
                );
            i32::from(first_glyph.advance) + second_left - first_right - 1
        };
        for (label, strike) in [("regular", regular), ("bold", bold)] {
            let mut over_one = Vec::new();
            let mut touched = Vec::new();
            let mut overlapping = Vec::new();
            for &first in &letters {
                for &second in &letters {
                    let ours = gap(strike, first, second);
                    let original = gap(wine, first, second);
                    if (ours - original).abs() > 1 {
                        over_one.push(format!("{first}{second}: {ours} vs {original}"));
                    }
                    if ours == 0 && original > 0 {
                        touched.push(format!("{first}{second}: {ours} vs {original}"));
                    }
                    if ours < 0 {
                        overlapping.push(format!("{first}{second}: {ours} vs {original}"));
                    }
                }
            }
            println!(
                "Classic Sans 8 pt 1x {label} letter pairs touching where Wine has a gap: {touched:?}"
            );
            println!(
                "Classic Sans 8 pt 1x {label} letter pairs differing from Wine by more than one column: {over_one:?}"
            );
            assert!(
                overlapping.is_empty(),
                "{label} letter pairs overlap: {overlapping:?}"
            );
            assert!(
                touched.is_empty(),
                "{label} letter pairs touch where Wine has a gap: {touched:?}"
            );
        }
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn classic_sans_two_x_advances_follow_one_x_without_overlap() {
        let font = Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf"
        ))
        .unwrap();
        let find = |weight, scale| {
            font.strikes
                .iter()
                .find(|strike| {
                    strike.point_size == 8 && strike.weight == weight && strike.scale == scale
                })
                .expect("strike")
        };
        for (label, one, two) in [
            ("regular", find(400, 1), find(400, 2)),
            ("bold", find(700, 1), find(700, 2)),
        ] {
            let mut exact = 0;
            let mut total = 0;
            for (&c, glyph_one) in &one.glyphs {
                let glyph_two = &two.glyphs[&c];
                let doubled = glyph_one.advance * 2;
                assert!(
                    glyph_two.advance >= doubled,
                    "{label} {c:?}: 2x advance {} is at least twice {}",
                    glyph_two.advance,
                    glyph_one.advance
                );
                let mut min_x = u16::MAX;
                let mut max_x = 0;
                for y in 0..glyph_two.height {
                    for x in 0..glyph_two.width {
                        if two.coverage(glyph_two, x, y) != 0 {
                            min_x = min_x.min(x);
                            max_x = max_x.max(x);
                        }
                    }
                }
                if min_x != u16::MAX {
                    let left = i32::from(glyph_two.left) + i32::from(min_x);
                    let right = i32::from(glyph_two.advance)
                        - (i32::from(glyph_two.left) + i32::from(max_x) + 1);
                    assert!(
                        left >= 0 && right >= 0,
                        "{label} {c:?}: 2x ink stays in its cell"
                    );
                }
                total += 1;
                if glyph_two.advance == doubled {
                    exact += 1;
                }
            }
            assert!(
                exact * 2 >= total,
                "{label}: most 2x advances are exactly twice the 1x advance ({exact}/{total})"
            );
        }
    }

    #[cfg(bevel_repo_tests)]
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
