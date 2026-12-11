//! Text: pre-drawn fonts, a glyph cache in the atlas, measuring and drawing (DESIGN.md §9).

mod font;

use std::collections::HashMap;

pub use font::Font;

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    render::{Atlas, DrawList},
};

/// How text is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextStyle {
    /// Point size at 96 DPI.
    pub size: u16,
    /// Synthesized like Windows does for bitmap fonts: each glyph overstruck one pixel to the
    /// right, one pixel wider.
    pub bold: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 8,
            bold: false,
        }
    }
}

/// Glyphs already copied into the atlas, keyed by (strike, character, bold).
#[derive(Default)]
pub(crate) struct GlyphCache {
    entries: HashMap<(usize, char, bool), Option<Rect>>,
}

impl GlyphCache {
    /// Forgets every glyph, for example after the font changed.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The atlas region holding the glyph, rasterizing it on first use. `None` for blank
    /// glyphs or a full atlas.
    fn get(
        &mut self,
        atlas: &mut Atlas,
        font: &Font,
        strike: usize,
        c: char,
        bold: bool,
    ) -> Option<Rect> {
        *self.entries.entry((strike, c, bold)).or_insert_with(|| {
            let strike = &font.strikes[strike];
            let glyph = strike.glyph(c)?;
            let extra = u16::from(bold);
            let (width, height) = (glyph.width + extra, glyph.height);
            if glyph.width == 0 || height == 0 {
                return None;
            }
            let region = atlas.allocate(width.into(), height.into())?;
            let mut rgba = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
            for y in 0..height {
                for x in 0..width {
                    let mut coverage = strike.coverage(glyph, x, y);
                    if bold && x > 0 {
                        coverage = coverage.max(strike.coverage(glyph, x - 1, y));
                    }
                    rgba.extend_from_slice(&[0xff, 0xff, 0xff, coverage]);
                }
            }
            atlas.write(region, &rgba);
            Some(region)
        })
    }
}

/// Splits a caption with a `&` mnemonic ("&File", "Save && Exit") into the text to show and
/// the index (in chars) of the underlined character.
pub(crate) fn parse_mnemonic(caption: &str) -> (String, Option<usize>) {
    let mut text = String::with_capacity(caption.len());
    let mut underline = None;
    let mut chars = caption.chars().peekable();
    let mut count = 0;
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => {}
                Some(next) => {
                    underline.get_or_insert(count);
                    text.push(next);
                    count += 1;
                    continue;
                }
                None => break,
            }
        }
        text.push(c);
        count += 1;
    }
    (text, underline)
}

/// Draws text into a draw list using a font and the glyph cache.
pub(crate) struct TextPainter<'a> {
    pub list: &'a mut DrawList,
    pub atlas: &'a mut Atlas,
    pub cache: &'a mut GlyphCache,
    pub font: Option<&'a Font>,
}

impl TextPainter<'_> {
    /// The size of `text` on one line.
    pub fn measure(&self, text: &str, style: TextStyle) -> Size {
        measure(self.font, text, style)
    }

    /// Draws `text` with its cell's top-left corner at `origin`, and underlines the
    /// `underline`th character. Returns the width drawn.
    pub fn draw(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        style: TextStyle,
        underline: Option<usize>,
    ) -> i32 {
        let Some(font) = self.font else { return 0 };
        let index = font.strike_index(style.size);
        let strike = &font.strikes[index];
        let extra = i32::from(style.bold);
        let mut x = origin.x;
        for (i, c) in text.chars().enumerate() {
            let Some((c, glyph)) = strike.glyph_or_fallback(c) else {
                continue;
            };
            let advance = i32::from(glyph.advance) + extra;
            if let Some(region) = self.cache.get(self.atlas, font, index, c, style.bold) {
                let dest = Rect::new(
                    x + i32::from(glyph.left),
                    origin.y + i32::from(glyph.top),
                    region.width,
                    region.height,
                );
                self.list.image(dest, region, color);
            }
            if underline == Some(i) {
                let y = origin.y + i32::from(strike.ascent) + 1;
                self.list.hline(x, y, advance - extra, color);
            }
            x += advance;
        }
        x - origin.x
    }
}

/// The size of `text` on one line; zero without a font.
pub(crate) fn measure(font: Option<&Font>, text: &str, style: TextStyle) -> Size {
    let Some(font) = font else {
        return Size::default();
    };
    let strike = &font.strikes[font.strike_index(style.size)];
    let extra = i32::from(style.bold);
    let width = text
        .chars()
        .filter_map(|c| strike.glyph_or_fallback(c))
        .map(|(_, glyph)| i32::from(glyph.advance) + extra)
        .sum();
    Size::new(width, i32::from(strike.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mnemonics() {
        assert_eq!(parse_mnemonic("&File"), ("File".into(), Some(0)));
        assert_eq!(parse_mnemonic("E&xit"), ("Exit".into(), Some(1)));
        assert_eq!(parse_mnemonic("Save && Exit"), ("Save & Exit".into(), None));
        assert_eq!(parse_mnemonic("a&&b&c"), ("a&bc".into(), Some(3)));
        assert_eq!(parse_mnemonic("trailing&"), ("trailing".into(), None));
    }

    #[test]
    fn measures_with_synthesized_bold() {
        let font = Font::from_bytes(&font::tests::tiny_font_bytes()).unwrap();
        let regular = TextStyle::default();
        let bold = TextStyle {
            bold: true,
            ..regular
        };
        assert_eq!(measure(Some(&font), "A A", regular), Size::new(8, 4));
        assert_eq!(measure(Some(&font), "A A", bold), Size::new(11, 4));
        assert_eq!(measure(None, "A", regular), Size::default());
    }

    #[test]
    fn draws_glyphs_and_underline() {
        let font = Font::from_bytes(&font::tests::tiny_font_bytes()).unwrap();
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(1);
        let mut painter = TextPainter {
            list: &mut list,
            atlas: &mut atlas,
            cache: &mut cache,
            font: Some(&font),
        };
        let width = painter.draw(
            Point::new(10, 20),
            "AA",
            Color::rgb(0),
            TextStyle::default(),
            Some(1),
        );
        assert_eq!(width, 6);
        // Two glyph quads plus one underline quad.
        assert_eq!(list.vertices.len(), 12);
        // The second glyph is cached, not rasterized again.
        assert_eq!(cache.entries.len(), 1);
    }
}
