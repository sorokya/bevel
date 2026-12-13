//! Text: pre-drawn fonts, a glyph cache in the atlas, measuring and drawing (DESIGN.md §9).

mod font;

use std::collections::HashMap;

pub use font::{Font, StrikeInfo};

/// A tiny two-glyph font for unit tests ('A' and ' ', 4 pixels high).
#[cfg(test)]
pub(crate) fn tiny_font() -> Font {
    Font::from_bytes(&font::tests::tiny_font_bytes()).expect("valid test font")
}

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    render::{Atlas, DrawList},
};

/// Which theme font role a piece of text is drawn with (`theme.ron`'s `fonts` table).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// Labels, buttons and every other ordinary widget caption.
    #[default]
    Ui,
    /// Menu bar and popup menu text.
    Menu,
    /// Window and dialog captions.
    Caption,
}

impl TextRole {
    pub(crate) const ALL: [TextRole; 3] = [TextRole::Ui, TextRole::Menu, TextRole::Caption];
}

/// How text is drawn: the theme role that selects a face, its point size at 96 DPI and
/// whether the bold strike (or a synthesized bold) is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextStyle {
    /// The theme font role whose face is used.
    pub role: TextRole,
    /// Point size at 96 DPI.
    pub size: u16,
    /// The bold weight: 700 when true, 400 otherwise.
    pub bold: bool,
}

impl Default for TextStyle {
    /// Classic's 8-point MS Sans Serif, regular.
    fn default() -> Self {
        Self {
            role: TextRole::Ui,
            size: 8,
            bold: false,
        }
    }
}

impl TextStyle {
    /// The Classic UI style, for docs and tests.
    pub const CLASSIC: Self = Self {
        role: TextRole::Ui,
        size: 8,
        bold: false,
    };
}

/// The active theme's styles for each text role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct TextStyles {
    pub ui: TextStyle,
    pub menu: TextStyle,
    pub caption: TextStyle,
}

/// A face and style together, for layout passes that measure text.
#[derive(Clone, Copy)]
pub(crate) struct TextLayout<'a> {
    pub font: Option<&'a Font>,
    pub style: TextStyle,
}

/// The fonts a paint context can select from by [`TextStyle::role`].
#[derive(Clone, Copy, Default)]
pub(crate) struct TextFonts<'a> {
    /// The app's font from `Ui::set_font`, used when a role's family is not supplied.
    pub default: Option<&'a Font>,
    pub ui: Option<&'a Font>,
    pub menu: Option<&'a Font>,
    pub caption: Option<&'a Font>,
}

impl<'a> TextFonts<'a> {
    /// The font for `role`, falling back to the app's default (Classic) font.
    pub(crate) fn get(&self, role: TextRole) -> Option<&'a Font> {
        let role_font = match role {
            TextRole::Ui => self.ui,
            TextRole::Menu => self.menu,
            TextRole::Caption => self.caption,
        };
        role_font.or(self.default)
    }

    /// A font set where every role uses the same face (tests and Classic).
    #[cfg(test)]
    pub(crate) fn uniform(font: Option<&'a Font>) -> Self {
        Self {
            default: font,
            ui: font,
            menu: font,
            caption: font,
        }
    }
}

/// Glyphs already copied into the atlas, keyed by (font, strike, character, bold), and images,
/// keyed by their id.
#[derive(Default)]
pub(crate) struct GlyphCache {
    entries: HashMap<(usize, usize, char, bool), Option<Rect>>,
    images: HashMap<u64, Option<Rect>>,
}

/// The largest side an image keeps in the atlas; bigger ones are scaled down to fit.
const MAX_IMAGE: u32 = crate::render::ATLAS_SIZE / 2;

/// The weight a [`TextStyle`] asks for: 700 when bold, 400 otherwise.
fn style_weight(bold: bool) -> u16 {
    if bold { 700 } else { 400 }
}

/// The strike for `style` at `scale`, and whether bold has to be synthesized because the
/// font has no bold strike at that size.
fn select_strike(font: &Font, style: TextStyle, scale: u8) -> (usize, bool) {
    let index = font.strike_index(style.size, style_weight(style.bold), scale);
    (index, style.bold && font.strikes[index].weight != 700)
}

/// Converts `value` from strike pixels by `numerator / denominator`, rounding to nearest.
///
/// The ratios text uses are exact (1× or 2×); the rounding keeps a 2× strike usable when the
/// display scale is not a multiple of it.
fn convert(value: i32, numerator: i32, denominator: i32) -> i32 {
    let scaled = value * numerator;
    if scaled >= 0 {
        (scaled + denominator / 2) / denominator
    } else {
        -((-scaled + denominator / 2) / denominator)
    }
}

impl GlyphCache {
    /// Forgets every glyph and image, for example after the font changed.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.images.clear();
    }

    /// The atlas region holding `image`, copying it in on first use. Images larger than
    /// half the atlas are scaled down (nearest neighbor) to fit.
    pub(crate) fn image(&mut self, atlas: &mut Atlas, image: &Image) -> Option<Rect> {
        *self.images.entry(image.id()).or_insert_with(|| {
            let (w, h) = (image.width(), image.height());
            let scale = (f64::from(MAX_IMAGE) / f64::from(w.max(h))).min(1.0);
            let (sw, sh) = (
                ((f64::from(w) * scale) as u32).max(1),
                ((f64::from(h) * scale) as u32).max(1),
            );
            let region = atlas.allocate(sw, sh)?;
            if (sw, sh) == (w, h) {
                atlas.write(region, image.rgba());
            } else {
                let mut rgba = Vec::with_capacity((sw * sh * 4) as usize);
                for y in 0..sh {
                    for x in 0..sw {
                        let c = image.pixel(x * w / sw, y * h / sh);
                        rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
                    }
                }
                atlas.write(region, &rgba);
            }
            Some(region)
        })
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
        *self
            .entries
            .entry((font.cache_id(), strike, c, bold))
            .or_insert_with(|| {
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

/// The lowercase accelerator letter of a caption (`"E&xit"` → `'x'`).
pub(crate) fn mnemonic_char(caption: &str) -> Option<char> {
    let (text, underline) = parse_mnemonic(caption);
    let c = text.chars().nth(underline?)?;
    c.to_lowercase().next()
}

/// Draws text into a draw list using a font and the glyph cache.
pub(crate) struct TextPainter<'a> {
    pub list: &'a mut DrawList,
    pub atlas: &'a mut Atlas,
    pub cache: &'a mut GlyphCache,
    /// The UI face (or the app's default), for direct measurements that do not name a role.
    pub font: Option<&'a Font>,
    /// The face for each text role.
    pub fonts: TextFonts<'a>,
}

impl TextPainter<'_> {
    /// The size of `text` on one line.
    pub fn measure(&self, text: &str, style: TextStyle) -> Size {
        measure(self.fonts.get(style.role), text, style)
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
        let Some(font) = self.fonts.get(style.role) else {
            return 0;
        };
        let ui_scale = self.list.scale();
        let scale = u8::try_from(ui_scale.min(2)).unwrap_or(1);
        let (index, synthetic_bold) = select_strike(font, style, scale);
        let strike = &font.strikes[index];
        // The pen and every glyph metric start in strike pixels and are converted to device
        // pixels. With a 1× strike at 2× that doubles each bitmap; with a 2× strike it places
        // every glyph on its own device pixels.
        let extra = i32::from(synthetic_bold);
        let (origin_x, origin_y) = (origin.x * ui_scale, origin.y * ui_scale);
        let strike_scale = i32::from(strike.scale);
        let mut pen = 0;
        let mut previous = None;
        for (i, c) in text.chars().enumerate() {
            let Some((c, glyph)) = strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                pen += i32::from(strike.kerning(previous, c));
            }
            let advance = i32::from(glyph.advance) + extra;
            if let Some(region) = self.cache.get(self.atlas, font, index, c, synthetic_bold) {
                let x = origin_x + convert(pen + i32::from(glyph.left), ui_scale, strike_scale);
                let y = origin_y + convert(i32::from(glyph.top), ui_scale, strike_scale);
                let dest = Rect::new(
                    x,
                    y,
                    convert(region.width, ui_scale, strike_scale).max(1),
                    convert(region.height, ui_scale, strike_scale).max(1),
                );
                self.list.image_device(dest, region, color);
            }
            if underline == Some(i) {
                let y =
                    origin_y + convert(i32::from(strike.ascent), ui_scale, strike_scale) + ui_scale;
                let dest = Rect::new(
                    origin_x + convert(pen, ui_scale, strike_scale),
                    y,
                    convert(advance - extra, ui_scale, strike_scale),
                    ui_scale,
                );
                self.list.fill_rect_device(dest, color);
            }
            pen += advance;
            previous = Some(c);
        }
        convert(pen, 1, strike_scale)
    }

    /// Draws `text` rotated 90° clockwise with its top-left corner at `origin`: the run
    /// reads top-to-bottom and its thickness grows to the right. Used by the vertical
    /// auto-hide tabs. Returns the run's length in logical pixels (the unrotated width).
    pub fn draw_rotated_cw(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        style: TextStyle,
    ) -> i32 {
        let Some(font) = self.fonts.get(style.role) else {
            return 0;
        };
        let ui_scale = self.list.scale();
        let scale = u8::try_from(ui_scale.min(2)).unwrap_or(1);
        let (index, synthetic_bold) = select_strike(font, style, scale);
        let strike = &font.strikes[index];
        let extra = i32::from(synthetic_bold);
        let (origin_x, origin_y) = (origin.x * ui_scale, origin.y * ui_scale);
        let strike_scale = i32::from(strike.scale);
        // The rotated block's thickness is one text line; its length is the run width.
        let thickness = convert(i32::from(strike.logical_height()), ui_scale, strike_scale);
        let mut pen = 0;
        let mut previous = None;
        for c in text.chars() {
            let Some((c, glyph)) = strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                pen += i32::from(strike.kerning(previous, c));
            }
            let advance = i32::from(glyph.advance) + extra;
            if let Some(region) = self.cache.get(self.atlas, font, index, c, synthetic_bold) {
                let x = convert(pen + i32::from(glyph.left), ui_scale, strike_scale);
                let y = convert(i32::from(glyph.top), ui_scale, strike_scale);
                let width = convert(region.width, ui_scale, strike_scale).max(1);
                let height = convert(region.height, ui_scale, strike_scale).max(1);
                // Clockwise: (x, y) becomes (thickness - y - height, x); the bitmap's
                // axes swap.
                let dest = Rect::new(
                    origin_x + thickness - (y + height),
                    origin_y + x,
                    height,
                    width,
                );
                self.list.image_device_rotated(dest, region, color, true);
            }
            pen += advance;
            previous = Some(c);
        }
        convert(pen, 1, strike_scale)
    }
}

/// The size of `text` on one line; zero without a font.
/// `text` cut to fit `width` with "..." at the end, as `DT_END_ELLIPSIS` does for list
/// view cells and header items. Returns `text` itself when it fits.
pub(crate) fn ellipsize<'t>(
    font: Option<&Font>,
    text: &'t str,
    width: i32,
    style: TextStyle,
) -> std::borrow::Cow<'t, str> {
    if measure(font, text, style).width <= width {
        return std::borrow::Cow::Borrowed(text);
    }
    let dots = measure(font, "...", style).width;
    let mut fitted = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = measure(font, c.encode_utf8(&mut [0; 4]), style).width;
        if used + w + dots > width {
            break;
        }
        used += w;
        fitted.push(c);
    }
    fitted.push_str("...");
    std::borrow::Cow::Owned(fitted)
}

pub(crate) fn measure(font: Option<&Font>, text: &str, style: TextStyle) -> Size {
    let Some(font) = font else {
        return Size::default();
    };
    let (index, synthetic_bold) = select_strike(font, style, 1);
    let strike = &font.strikes[index];
    let extra = i32::from(synthetic_bold);
    let mut width = 0;
    let mut previous = None;
    for c in text.chars() {
        let Some((c, glyph)) = strike.glyph_or_fallback(c) else {
            continue;
        };
        if let Some(previous) = previous {
            width += i32::from(strike.logical_kerning(previous, c));
        }
        width += i32::from(strike.logical_advance(glyph)) + extra;
        previous = Some(c);
    }
    Size::new(width, i32::from(strike.logical_height()))
}

/// The width of every prefix of `text` on one line, from the empty prefix to the whole text:
/// `text.chars().count() + 1` entries, each equal to [`measure`] of that prefix.
///
/// An [`Edit`](crate::Edit) needs the caret x before and after every character it shows.
/// Measuring each prefix with [`measure`] is quadratic, which only shows on a long
/// single-line text: the appearance example's scheme RON is over 10,000 characters once a
/// themed scheme is loaded, and repainting that box measured 11 s in an unoptimized WASM
/// build (and the same work runs for every caret hit test). This walks the characters once.
pub(crate) fn prefix_widths(font: Option<&Font>, text: &str, style: TextStyle) -> Vec<i32> {
    let mut widths = Vec::with_capacity(text.len() + 1);
    widths.push(0);
    let Some(font) = font else {
        widths.resize(text.chars().count() + 1, 0);
        return widths;
    };
    let (index, synthetic_bold) = select_strike(font, style, 1);
    let strike = &font.strikes[index];
    let extra = i32::from(synthetic_bold);
    let mut width = 0;
    let mut previous = None;
    for c in text.chars() {
        if let Some((c, glyph)) = strike.glyph_or_fallback(c) {
            if let Some(previous) = previous {
                width += i32::from(strike.logical_kerning(previous, c));
            }
            width += i32::from(strike.logical_advance(glyph)) + extra;
            previous = Some(c);
        }
        widths.push(width);
    }
    widths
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
        assert_eq!(mnemonic_char("E&xit"), Some('x'));
        assert_eq!(mnemonic_char("&Open"), Some('o'));
        assert_eq!(mnemonic_char("Save && Exit"), None);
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

    fn v2_font(strikes: &[font::tests::TestStrike]) -> Font {
        Font::from_bytes(&font::tests::v2_font_bytes(strikes)).unwrap()
    }

    #[test]
    fn prefix_widths_match_measure_for_every_prefix() {
        let regular = TextStyle::default();
        let bold = TextStyle {
            bold: true,
            ..regular
        };
        let font = Font::from_bytes(&font::tests::tiny_font_bytes()).unwrap();
        for style in [regular, bold] {
            for text in ["", "A", "A A", "AVA WA", "the whole scheme as one line"] {
                let widths = prefix_widths(Some(&font), text, style);
                assert_eq!(widths.len(), text.chars().count() + 1);
                for (index, width) in widths.iter().enumerate() {
                    let prefix: String = text.chars().take(index).collect();
                    assert_eq!(
                        *width,
                        measure(Some(&font), &prefix, style).width,
                        "{text:?}, prefix {index}"
                    );
                }
            }
        }
        // Without a font every position is zero, one per character.
        assert_eq!(prefix_widths(None, "abc", regular), [0, 0, 0, 0]);
    }

    #[test]
    fn uses_a_bold_strike_when_one_exists() {
        let regular =
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 0, 1, 2, 2, &[255; 4]);
        let bold =
            font::tests::TestStrike::new(8, 1, 700, 4, 3).bitmap('A', 5, 0, 0, 5, 2, &[200; 10]);
        let font = v2_font(&[regular, bold]);
        let style = TextStyle {
            size: 8,
            bold: true,
            ..TextStyle::default()
        };
        // The real bold strike's advance is used; a synthesized bold adds one logical pixel.
        assert_eq!(measure(Some(&font), "A", style), Size::new(5, 4));
        let regular_only = v2_font(&[
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 0, 1, 2, 2, &[255; 4])
        ]);
        assert_eq!(
            measure(Some(&regular_only), "A", style),
            Size::new(4, 4),
            "no bold strike: the regular glyph is overstruck"
        );
    }

    #[test]
    fn selects_a_two_times_strike_on_a_two_times_draw_list() {
        let strikes = [
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 1, 1, 2, 2, &[255; 4]),
            font::tests::TestStrike::new(8, 2, 400, 8, 6).bitmap('A', 6, 3, 1, 5, 3, &[128; 15]),
        ];
        let font = v2_font(&strikes);
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(2);
        let mut painter = TextPainter {
            list: &mut list,
            atlas: &mut atlas,
            cache: &mut cache,
            font: Some(&font),
            fonts: TextFonts::uniform(Some(&font)),
        };
        let width = painter.draw(
            Point::new(5, 7),
            "A",
            Color::rgb(0),
            TextStyle::default(),
            None,
        );
        // The 2× strike's 6-pixel advance is 3 logical pixels.
        assert_eq!(width, 3);
        // It is placed on device pixels: 5×2 + left 3 = 13, 7×2 + top 1 = 15,
        // with the native 5×3 bitmap.
        let positions: Vec<_> = painter
            .list
            .vertices
            .iter()
            .map(|v| (v.position[0] as i32, v.position[1] as i32))
            .collect();
        assert_eq!(
            positions,
            [(13, 15), (18, 15), (18, 18), (13, 18)],
            "2× strike at device positions"
        );
    }

    #[test]
    fn rotated_text_swaps_the_axes_and_reads_top_to_bottom() {
        let font = v2_font(&[
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 4, 2, 1, 3, 2, &[255; 6])
        ]);
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(1);
        let mut painter = TextPainter {
            list: &mut list,
            atlas: &mut atlas,
            cache: &mut cache,
            font: Some(&font),
            fonts: TextFonts::uniform(Some(&font)),
        };
        let length =
            painter.draw_rotated_cw(Point::new(10, 5), "A", Color::rgb(0), TextStyle::default());
        assert_eq!(length, 4, "the unrotated advance is the run length");
        let positions: Vec<_> = painter
            .list
            .vertices
            .iter()
            .map(|v| (v.position[0] as i32, v.position[1] as i32))
            .collect();
        // Origin (10,5), block thickness 4, glyph left 2, top 1, 3×2 bitmap: the quad is
        // 2 wide and 3 tall at (11,7), so the run grows downward and the glyph is turned.
        assert_eq!(positions, [(11, 7), (13, 7), (13, 10), (11, 10)]);
    }

    #[test]
    fn pixel_doubles_the_one_times_strike_without_a_two_times_strike() {
        let font = v2_font(&[
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 1, 1, 2, 2, &[255; 4])
        ]);
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(2);
        let mut painter = TextPainter {
            list: &mut list,
            atlas: &mut atlas,
            cache: &mut cache,
            font: Some(&font),
            fonts: TextFonts::uniform(Some(&font)),
        };
        let width = painter.draw(
            Point::new(5, 7),
            "A",
            Color::rgb(0),
            TextStyle::default(),
            None,
        );
        assert_eq!(width, 3, "measurement stays in logical pixels");
        let positions: Vec<_> = painter
            .list
            .vertices
            .iter()
            .map(|v| (v.position[0] as i32, v.position[1] as i32))
            .collect();
        // The 1× glyph is drawn at 2×: left 1 and top 1 become 2 device pixels.
        assert_eq!(positions, [(12, 16), (16, 16), (16, 20), (12, 20)]);
    }

    #[test]
    fn eight_bit_coverage_reaches_the_atlas_alpha() {
        let font = v2_font(&[font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap(
            'A',
            2,
            0,
            1,
            2,
            1,
            &[64, 200],
        )]);
        let (mut atlas, mut cache) = (Atlas::new(), GlyphCache::default());
        let region = cache.get(&mut atlas, &font, 0, 'A', false).unwrap();
        let (_, pixels) = atlas.take_dirty().unwrap();
        let size = crate::render::ATLAS_SIZE as usize;
        let alpha = |x: usize, y: usize| {
            pixels[((region.y as usize + y) * size + region.x as usize + x) * 4 + 3]
        };
        assert_eq!(alpha(0, 0), 64);
        assert_eq!(alpha(1, 0), 200);
    }

    #[test]
    fn applies_kerning_from_the_strike() {
        let font = v2_font(&[font::tests::TestStrike::new(8, 1, 400, 4, 3)
            .bitmap('A', 3, 0, 1, 2, 2, &[255; 4])
            .bitmap('V', 3, 0, 1, 2, 2, &[255; 4])
            .kern('A', 'V', -1)]);
        assert_eq!(
            measure(Some(&font), "AV", TextStyle::default()),
            Size::new(5, 4)
        );
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(1);
        let mut painter = TextPainter {
            list: &mut list,
            atlas: &mut atlas,
            cache: &mut cache,
            font: Some(&font),
            fonts: TextFonts::uniform(Some(&font)),
        };
        let width = painter.draw(
            Point::new(0, 0),
            "AV",
            Color::rgb(0),
            TextStyle::default(),
            None,
        );
        assert_eq!(width, 5);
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
            fonts: TextFonts::uniform(Some(&font)),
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
