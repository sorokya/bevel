//! Pre-drawn bitmap fonts in bevel's `.bvf` format (DESIGN.md §9.1), produced by
//! `tools/fontgen`.
//!
//! # Format, version 1
//!
//! All integers are little-endian.
//!
//! ```text
//! magic          b"BVLF"
//! version        u8 = 1
//! strike_count   u8
//! strike × strike_count:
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
//! ```

use std::{collections::HashMap, sync::Arc};

use crate::{Error, error::ErrorKind};

const MAGIC: &[u8; 4] = b"BVLF";
const VERSION: u8 = 1;

/// A font: one or more pre-drawn sizes ("strikes") of a typeface.
///
/// Fonts are shipped separately from bevel with their own licenses; load one with
/// [`Font::from_bytes`] and install it with [`Ui::set_font`](crate::Ui::set_font).
#[derive(Clone)]
pub struct Font {
    pub(crate) strikes: Arc<Vec<Strike>>,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Font")
            .field("name", &self.strikes.first().map(|s| s.name.as_str()))
            .field(
                "sizes",
                &self
                    .strikes
                    .iter()
                    .map(|s| s.point_size)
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
    bits: u8,
    glyphs: HashMap<char, Glyph>,
    data: Vec<u8>,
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
        if version != VERSION {
            return Err(invalid(format!("unsupported .bvf version {version}")));
        }
        let strike_count = reader.u8()?;
        let mut strikes = Vec::with_capacity(strike_count.into());
        for _ in 0..strike_count {
            strikes.push(reader.strike()?);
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

    /// The point sizes this font was drawn at.
    pub fn sizes(&self) -> impl Iterator<Item = u16> + '_ {
        self.strikes.iter().map(|strike| strike.point_size)
    }

    /// The index of the strike for `point_size`: an exact match, otherwise the closest.
    pub(crate) fn strike_index(&self, point_size: u16) -> usize {
        self.strikes
            .iter()
            .enumerate()
            .min_by_key(|(_, strike)| strike.point_size.abs_diff(point_size))
            .map_or(0, |(index, _)| index)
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

    fn strike(&mut self) -> Result<Strike, Error> {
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
        Ok(Strike {
            name,
            point_size,
            height,
            ascent,
            bits,
            glyphs,
            data,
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
        out.extend_from_slice(&[VERSION, 1]);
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

    #[test]
    fn parses_a_font() {
        let font = Font::from_bytes(&tiny_font_bytes()).unwrap();
        assert_eq!(font.name(), "Tiny");
        assert_eq!(font.sizes().collect::<Vec<_>>(), [8]);
        let strike = &font.strikes[0];
        let glyph = *strike.glyph('A').unwrap();
        assert_eq!((glyph.advance, glyph.width, glyph.height), (3, 2, 2));
        assert_eq!(strike.coverage(&glyph, 0, 0), 0xff);
        assert_eq!(strike.coverage(&glyph, 1, 0), 0);
        assert_eq!(strike.coverage(&glyph, 1, 1), 0xff);
        assert_eq!(strike.glyph_or_fallback('Z').map(|(c, _)| c), Some(' '));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Font::from_bytes(b"nope").is_err());
        let bytes = tiny_font_bytes();
        assert!(Font::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    }
}
