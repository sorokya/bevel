//! Text: pre-drawn fonts, a glyph cache in the atlas, measuring and drawing (DESIGN.md §9).

mod font;

use std::collections::HashMap;

pub use font::{Font, StrikeInfo};

/// A tiny two-glyph font for unit tests ('A' and ' ', 4 pixels high).
#[cfg(test)]
pub(crate) fn tiny_font() -> Font {
    Font::from_bytes(&font::tests::tiny_font_bytes()).expect("valid test font")
}

/// The tiny test font with its strike height changed, for font-dependent size tests.
#[cfg(test)]
pub(crate) fn test_font_with_height(height: u16) -> Font {
    let mut bytes = font::tests::tiny_font_bytes();
    let name_len = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let height_at = 8 + name_len + 2; // after name_len, name and point_size
    bytes[height_at..height_at + 2].copy_from_slice(&height.to_le_bytes());
    Font::from_bytes(&bytes).expect("valid test font")
}

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    render::{Atlas, DrawList},
};

/// A quarter-turn rotation for text and glyph runs.
///
/// Only whole quarter turns are supported: the glyph bitmaps are transposed at whole-pixel
/// positions, exactly as GDI draws a font with a 900 or 2700 escapement. There is no
/// filtering; 1-bit and 8-bit coverage both stay crisp at every `ui_scale`.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum TextRotation {
    /// Normal, left-to-right text.
    #[default]
    None,
    /// 90° clockwise: the run reads top to bottom and grows to the right.
    Cw90,
    /// 90° counter-clockwise: the run reads bottom to top and grows to the left.
    Ccw90,
}

impl TextRotation {
    /// Swaps the width and height of a measured run when the text is turned.
    pub(crate) fn apply(self, size: Size) -> Size {
        match self {
            TextRotation::None => size,
            TextRotation::Cw90 | TextRotation::Ccw90 => Size::new(size.height, size.width),
        }
    }
}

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
    /// Draws a synthetic italic/oblique shear (preview document tabs).
    pub italic: bool,
}

impl Default for TextStyle {
    /// Classic's 8-point MS Sans Serif, regular.
    fn default() -> Self {
        Self {
            role: TextRole::Ui,
            size: 8,
            bold: false,
            italic: false,
        }
    }
}

impl TextStyle {
    /// The Classic UI style, for docs and tests.
    pub const CLASSIC: Self = Self {
        role: TextRole::Ui,
        size: 8,
        bold: false,
        italic: false,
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
    entries: HashMap<(usize, usize, char, bool, bool), Option<Rect>>,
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
        italic: bool,
    ) -> Option<Rect> {
        *self
            .entries
            .entry((font.cache_id(), strike, c, bold, italic))
            .or_insert_with(|| {
                let strike = &font.strikes[strike];
                let glyph = strike.glyph(c)?;
                let extra = u16::from(bold);
                let (width, height) = (glyph.width + extra, glyph.height);
                if glyph.width == 0 || height == 0 {
                    return None;
                }
                // An italic run is a synthetic shear: each row shifts right by a
                // quarter of its height above the baseline (classic bitmap italic).
                let shear = if italic {
                    (height.saturating_sub(1) / 4).max(1)
                } else {
                    0
                };
                let out_width = width + shear;
                let region = atlas.allocate(out_width.into(), height.into())?;
                let mut rgba = Vec::with_capacity(usize::from(out_width) * usize::from(height) * 4);
                for y in 0..height {
                    let shift = if italic { (height - 1 - y) / 4 } else { 0 };
                    for x in 0..out_width {
                        let src = i32::from(x) - i32::from(shift);
                        let mut coverage = 0;
                        if src >= 0 && src < i32::from(width) {
                            let src = u16::try_from(src).unwrap_or(0);
                            coverage = strike.coverage(glyph, src, y);
                            if bold && src > 0 {
                                coverage = coverage.max(strike.coverage(glyph, src - 1, y));
                            }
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

    /// The size `text` occupies when turned by `rotation`: for a quarter turn the run's
    /// width becomes its height and one text line becomes its width.
    pub fn measure_rotated(&self, text: &str, style: TextStyle, rotation: TextRotation) -> Size {
        measure_rotated(self.fonts.get(style.role), text, style, rotation)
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
        // Pen positions and the returned width come from the same logical 96 DPI strike
        // that `measure` uses, so a 2x strike's different hinted advances cannot make the
        // drawn run wider or narrower than the layout rectangle. The glyph bitmaps still
        // come from the 2x strike when one exists.
        let (metric_index, synthetic_metric) = select_strike(font, style, 1);
        let metric_strike = &font.strikes[metric_index];
        let metric_extra = i32::from(synthetic_metric);
        let (origin_x, origin_y) = (origin.x * ui_scale, origin.y * ui_scale);
        let strike_scale = i32::from(strike.scale);
        let mut pen = 0;
        let mut previous = None;
        for (i, c) in text.chars().enumerate() {
            let Some((mc, mglyph)) = metric_strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                pen += i32::from(metric_strike.logical_kerning(previous, mc));
            }
            let logical_advance = i32::from(metric_strike.logical_advance(mglyph));
            let advance = logical_advance + metric_extra;
            if let Some((_, glyph)) = strike.glyph_or_fallback(c)
                && let Some(region) =
                    self.cache
                        .get(self.atlas, font, index, c, synthetic_bold, style.italic)
            {
                let x = origin_x
                    + pen * ui_scale
                    + convert(i32::from(glyph.left), ui_scale, strike_scale);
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
                    origin_x + pen * ui_scale,
                    y,
                    logical_advance * ui_scale,
                    ui_scale,
                );
                self.list.fill_rect_device(dest, color);
            }
            pen += advance;
            previous = Some(mc);
        }
        pen
    }

    /// Draws `text` turned by `rotation` with the block's top-left corner at `origin`.
    ///
    /// [`TextRotation::Cw90`] reads top to bottom and grows to the right (the vertical
    /// auto-hide tabs); [`TextRotation::Ccw90`] reads bottom to top and grows to the left.
    /// Each glyph is placed on whole device pixels and its bitmap is transposed, so the
    /// result at 1× is the exact pixel transpose of [`draw`](Self::draw). Returns the run's
    /// length in logical pixels (the unrotated width).
    pub fn draw_rotated(
        &mut self,
        origin: Point,
        text: &str,
        color: Color,
        style: TextStyle,
        rotation: TextRotation,
    ) -> i32 {
        if rotation == TextRotation::None {
            return self.draw(origin, text, color, style, None);
        }
        let Some(font) = self.fonts.get(style.role) else {
            return 0;
        };
        let ui_scale = self.list.scale();
        let scale = u8::try_from(ui_scale.min(2)).unwrap_or(1);
        let (index, synthetic_bold) = select_strike(font, style, scale);
        let strike = &font.strikes[index];
        let (metric_index, synthetic_metric) = select_strike(font, style, 1);
        let metric_strike = &font.strikes[metric_index];
        let metric_extra = i32::from(synthetic_metric);
        let (origin_x, origin_y) = (origin.x * ui_scale, origin.y * ui_scale);
        let strike_scale = i32::from(strike.scale);
        // The rotated block's thickness is one text line; its length is the run width in
        // the same logical strike metrics that layout used.
        let mut run = 0;
        let mut previous = None;
        for c in text.chars() {
            let Some((mc, mglyph)) = metric_strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                run += i32::from(metric_strike.logical_kerning(previous, mc));
            }
            run += i32::from(metric_strike.logical_advance(mglyph)) + metric_extra;
            previous = Some(mc);
        }
        let thickness = i32::from(metric_strike.logical_height()) * ui_scale;
        let run_device = run * ui_scale;
        let mut pen = 0;
        let mut previous = None;
        for c in text.chars() {
            let Some((mc, mglyph)) = metric_strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                pen += i32::from(metric_strike.logical_kerning(previous, mc));
            }
            let advance = i32::from(metric_strike.logical_advance(mglyph)) + metric_extra;
            if let Some((_, glyph)) = strike.glyph_or_fallback(c)
                && let Some(region) =
                    self.cache
                        .get(self.atlas, font, index, c, synthetic_bold, style.italic)
            {
                let x = pen * ui_scale + convert(i32::from(glyph.left), ui_scale, strike_scale);
                let y = convert(i32::from(glyph.top), ui_scale, strike_scale);
                let width = convert(region.width, ui_scale, strike_scale).max(1);
                let height = convert(region.height, ui_scale, strike_scale).max(1);
                // The block is thickness wide and run-long. Clockwise maps (x, y) to
                // (thickness - y - height, x); counter-clockwise to (y, run - x - width).
                let dest = match rotation {
                    TextRotation::Cw90 => Rect::new(
                        origin_x + thickness - (y + height),
                        origin_y + x,
                        height,
                        width,
                    ),
                    TextRotation::Ccw90 => Rect::new(
                        origin_x + y,
                        origin_y + run_device - (x + width),
                        height,
                        width,
                    ),
                    TextRotation::None => unreachable!(),
                };
                self.list
                    .image_device_rotated(dest, region, color, rotation);
            }
            pen += advance;
            previous = Some(mc);
        }
        run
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

impl Font {
    /// The size of one line of `text` in `size` points at 96 DPI, the same cell
    /// [`render_line`](Self::render_line) rasterizes. Unlike
    /// [`Ui::text_size`](crate::Ui::text_size), this measures a report's own face rather than
    /// the active theme's UI role.
    pub fn line_size(&self, text: &str, size: u16, bold: bool) -> Size {
        measure(
            Some(self),
            text,
            TextStyle {
                role: TextRole::Ui,
                size,
                bold,
                italic: false,
            },
        )
    }

    /// Rasterizes one line of `text` into a new transparent image at 96 DPI, for callers
    /// that composite a page offscreen (a print preview rendering the page once and scaling
    /// it). The image's top-left is the same cell origin a [`Canvas`](crate::Canvas) text
    /// command uses and its size is [`Ui::text_size`](crate::Ui::text_size): the 1× strike
    /// for `size` and `bold`, sampled back to 96 DPI when the face only has a 2× strike.
    ///
    /// Pixels carry `color`'s RGB and the strike's coverage in the alpha channel. Synthetic
    /// bold (a face without a 700-weight strike) widens the glyph and advances by one pixel,
    /// matching what the painter draws.
    pub fn render_line(&self, text: &str, size: u16, bold: bool, color: Color) -> Image {
        let style = TextStyle {
            role: TextRole::Ui,
            size,
            bold,
            italic: false,
        };
        let (index, synthetic_bold) = select_strike(self, style, 1);
        let strike = &self.strikes[index];
        let measured = measure(Some(self), text, style);
        let extra = i32::from(synthetic_bold);
        let strike_scale = i32::from(strike.scale).max(1);
        let width = (measured.width * strike_scale).max(1);
        let height = (measured.height * strike_scale).max(1);
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        let mut pen = 0;
        let mut previous = None;
        for c in text.chars() {
            let Some((c, glyph)) = strike.glyph_or_fallback(c) else {
                continue;
            };
            if let Some(previous) = previous {
                pen += i32::from(strike.kerning(previous, c));
            }
            let (gx, gy) = (pen + i32::from(glyph.left), i32::from(glyph.top));
            let (gw, gh) = (i32::from(glyph.width), i32::from(glyph.height));
            for y in 0..gh {
                for x in 0..gw + extra {
                    let mut coverage = if x < gw {
                        strike.coverage(glyph, x as u16, y as u16)
                    } else {
                        0
                    };
                    if synthetic_bold && x > 0 {
                        coverage = coverage.max(strike.coverage(glyph, (x - 1) as u16, y as u16));
                    }
                    if coverage == 0 {
                        continue;
                    }
                    let (px, py) = (gx + x, gy + y);
                    if px < 0 || py < 0 || px >= width || py >= height {
                        continue;
                    }
                    let at = ((py * width + px) * 4) as usize;
                    if coverage >= rgba[at + 3] {
                        rgba[at..at + 4].copy_from_slice(&[color.r, color.g, color.b, coverage]);
                    }
                }
            }
            pen += i32::from(glyph.advance) + extra;
            previous = Some(c);
        }
        let image =
            Image::from_rgba(width as u32, height as u32, rgba).expect("the line's pixel count");
        if strike_scale == 1 {
            image
        } else {
            downscale(
                &image,
                measured.width.max(1) as u32,
                measured.height.max(1) as u32,
            )
        }
    }
}

/// Box-filters `source` to `width × height`; used to sample a 2× strike back to 96 DPI.
fn downscale(source: &Image, width: u32, height: u32) -> Image {
    let (sw, sh) = (source.width().max(1), source.height().max(1));
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let y0 = y * sh / height;
        let y1 = ((y + 1) * sh).div_ceil(height).max(y0 + 1).min(sh);
        for x in 0..width {
            let x0 = x * sw / width;
            let x1 = ((x + 1) * sw).div_ceil(width).max(x0 + 1).min(sw);
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let color = source.pixel(sx, sy);
                    for (sum, channel) in sum.iter_mut().zip([color.r, color.g, color.b, color.a]) {
                        *sum += u32::from(channel);
                    }
                }
            }
            let count = ((x1 - x0) * (y1 - y0)).max(1);
            rgba.extend_from_slice(&[
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                (sum[3] / count) as u8,
            ]);
        }
    }
    Image::from_rgba(width, height, rgba).expect("the scaled line's pixel count")
}

/// The size of `text` turned by `rotation`; a quarter turn swaps the measured axes.
pub(crate) fn measure_rotated(
    font: Option<&Font>,
    text: &str,
    style: TextStyle,
    rotation: TextRotation,
) -> Size {
    rotation.apply(measure(font, text, style))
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

    #[test]
    fn italic_glyphs_are_sheared_and_cached_separately() {
        // An 8×8 full block: the synthetic italic shear shifts the top rows right by one
        // pixel (7 / 4) and keeps the bottom rows in place, padding the right column.
        let font =
            v2_font(&[font::tests::TestStrike::new(8, 1, 400, 8, 6)
                .bitmap('A', 8, 0, 0, 8, 8, &[255; 64])]);
        let regular = TextStyle::default();
        let italic = TextStyle {
            italic: true,
            ..regular
        };
        assert!(italic.italic && !regular.italic);
        assert_eq!(
            measure(Some(&font), "AA", italic),
            measure(Some(&font), "AA", regular),
            "italic keeps the strike advances and measurement"
        );
        let (mut atlas, mut cache) = (Atlas::new(), GlyphCache::default());
        let upright = cache.get(&mut atlas, &font, 0, 'A', false, false).unwrap();
        let slanted = cache.get(&mut atlas, &font, 0, 'A', false, true).unwrap();
        assert_eq!((upright.width, upright.height), (8, 8));
        assert_eq!(
            (slanted.width, slanted.height),
            (9, 8),
            "the atlas region gains the shear column"
        );
        let (_, pixels) = atlas.take_dirty().unwrap();
        let stride = crate::render::ATLAS_SIZE as usize;
        let alpha = |region: Rect, x: usize, y: usize| {
            pixels[((region.y as usize + y) * stride + region.x as usize + x) * 4 + 3]
        };
        for x in 0..8 {
            assert_eq!(alpha(upright, x, 0), 255, "upright top row {x}");
            assert_eq!(alpha(upright, x, 7), 255, "upright bottom row {x}");
        }
        for x in 0..9 {
            let top = alpha(slanted, x, 0);
            let bottom = alpha(slanted, x, 7);
            assert_eq!(
                top,
                if x == 0 { 0 } else { 255 },
                "italic top row shifts right: x={x}"
            );
            assert_eq!(
                bottom,
                if x == 8 { 0 } else { 255 },
                "italic bottom row stays in place: x={x}"
            );
        }
    }

    fn v2_font(strikes: &[font::tests::TestStrike]) -> Font {
        Font::from_bytes(&font::tests::v2_font_bytes(strikes)).unwrap()
    }

    /// Samples the glyph quads in `list` from the atlas with nearest-neighbor filtering,
    /// as the wgpu backend does, into a tightly packed coverage grid.
    fn rasterize(list: &DrawList, pixels: &[u8], area: Rect) -> Vec<Vec<u8>> {
        let stride = crate::render::ATLAS_SIZE as usize;
        let mut out = vec![vec![0u8; area.width as usize]; area.height as usize];
        for quad in list.vertices.as_chunks::<4>().0 {
            let (x0, y0) = (quad[0].position[0], quad[0].position[1]);
            let (x1, y1) = (quad[2].position[0], quad[2].position[1]);
            let (w, h) = ((x1 - x0) as i32, (y1 - y0) as i32);
            let uv = |i: usize| (quad[i].uv[0], quad[i].uv[1]);
            let (tl, tr, bl) = (uv(0), uv(1), uv(3));
            for py in y0 as i32..y1 as i32 {
                for px in x0 as i32..x1 as i32 {
                    if !area.contains(Point::new(px, py)) {
                        continue;
                    }
                    let u = (px as f32 + 0.5 - x0) / w as f32;
                    let v = (py as f32 + 0.5 - y0) / h as f32;
                    let sx = tl.0 + (tr.0 - tl.0) * u + (bl.0 - tl.0) * v;
                    let sy = tl.1 + (tr.1 - tl.1) * u + (bl.1 - tl.1) * v;
                    let (tx, ty) = ((sx * stride as f32) as usize, (sy * stride as f32) as usize);
                    out[(py - area.y) as usize][(px - area.x) as usize] =
                        pixels[(ty * stride + tx) * 4 + 3];
                }
            }
        }
        out
    }

    fn render_glyph(
        font: &Font,
        rotation: TextRotation,
        ui_scale: i32,
        area: Size,
    ) -> Vec<Vec<u8>> {
        let (mut list, mut atlas, mut cache) =
            (DrawList::new(), Atlas::new(), GlyphCache::default());
        list.reset(ui_scale);
        {
            let mut painter = TextPainter {
                list: &mut list,
                atlas: &mut atlas,
                cache: &mut cache,
                font: Some(font),
                fonts: TextFonts::uniform(Some(font)),
            };
            painter.draw_rotated(
                Point::default(),
                "A",
                Color::rgb(0),
                TextStyle::default(),
                rotation,
            );
        }
        let (_, pixels) = atlas.take_dirty().expect("the glyph is copied in");
        rasterize(
            &list,
            pixels,
            Rect::from_origin_size(Point::default(), area),
        )
    }

    #[test]
    fn rotated_glyphs_are_exact_pixel_transposes() {
        for (bits, coverage) in [
            (1, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0][..]),
            (8, &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120][..]),
        ] {
            let font = v2_font(&[font::tests::TestStrike::new(8, 1, 400, 6, 4)
                .bits(bits)
                .bitmap('A', 5, 1, 1, 4, 3, coverage)]);
            let size = measure(Some(&font), "A", TextStyle::default());
            assert_eq!(size, Size::new(5, 6));
            let normal = render_glyph(&font, TextRotation::None, 1, size);
            let clockwise =
                render_glyph(&font, TextRotation::Cw90, 1, TextRotation::Cw90.apply(size));
            let counter_clockwise = render_glyph(
                &font,
                TextRotation::Ccw90,
                1,
                TextRotation::Ccw90.apply(size),
            );
            let (w, h) = (size.width as usize, size.height as usize);
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(
                        clockwise[x][h - 1 - y],
                        normal[y][x],
                        "{bits}-bit clockwise pixel ({x}, {y})"
                    );
                    assert_eq!(
                        counter_clockwise[w - 1 - x][y],
                        normal[y][x],
                        "{bits}-bit counter-clockwise pixel ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn rotated_glyphs_are_exact_transposes_at_two_times() {
        let font = v2_font(&[font::tests::TestStrike::new(8, 1, 400, 6, 4).bitmap(
            'A',
            5,
            1,
            1,
            4,
            3,
            &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120],
        )]);
        let size = measure(Some(&font), "A", TextStyle::default());
        let device = Size::new(size.width * 2, size.height * 2);
        let normal = render_glyph(&font, TextRotation::None, 2, device);
        let clockwise = render_glyph(
            &font,
            TextRotation::Cw90,
            2,
            Size::new(device.height, device.width),
        );
        let counter_clockwise = render_glyph(
            &font,
            TextRotation::Ccw90,
            2,
            Size::new(device.height, device.width),
        );
        let (w, h) = (device.width as usize, device.height as usize);
        for y in 0..h {
            for x in 0..w {
                assert_eq!(
                    clockwise[x][h - 1 - y],
                    normal[y][x],
                    "2× clockwise pixel ({x}, {y})"
                );
                assert_eq!(
                    counter_clockwise[w - 1 - x][y],
                    normal[y][x],
                    "2× counter-clockwise pixel ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn rotated_measurement_swaps_the_axes() {
        let font =
            v2_font(&[font::tests::TestStrike::new(8, 1, 400, 6, 4)
                .bitmap('A', 5, 1, 1, 4, 3, &[255; 12])]);
        let style = TextStyle::default();
        assert_eq!(
            measure_rotated(Some(&font), "A", style, TextRotation::None),
            Size::new(5, 6)
        );
        assert_eq!(
            measure_rotated(Some(&font), "A", style, TextRotation::Cw90),
            Size::new(6, 5)
        );
        assert_eq!(
            measure_rotated(Some(&font), "A", style, TextRotation::Ccw90),
            Size::new(6, 5)
        );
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
        let length = painter.draw_rotated(
            Point::new(10, 5),
            "A",
            Color::rgb(0),
            TextStyle::default(),
            TextRotation::Cw90,
        );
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
    fn two_times_draw_uses_logical_advances_matching_measure() {
        let font = v2_font(&[
            font::tests::TestStrike::new(8, 1, 400, 4, 3).bitmap('A', 3, 1, 1, 2, 2, &[255; 4]),
            font::tests::TestStrike::new(8, 2, 400, 8, 6).bitmap('A', 8, 2, 2, 4, 4, &[255; 16]),
        ]);
        assert_eq!(
            measure(Some(&font), "AA", TextStyle::default()),
            Size::new(6, 4)
        );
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
            Point::new(0, 0),
            "AA",
            Color::rgb(0),
            TextStyle::default(),
            None,
        );
        assert_eq!(width, 6, "the drawn width matches the logical measure");
        let min_x = painter
            .list
            .vertices
            .iter()
            .map(|v| v.position[0] as i32)
            .min()
            .unwrap();
        let max_x = painter
            .list
            .vertices
            .iter()
            .map(|v| v.position[0] as i32)
            .max()
            .unwrap();
        assert!(
            min_x == 2,
            "first glyph starts at its left bearing: {min_x}"
        );
        assert!(
            max_x <= 4 + 6 + 2,
            "the run stays inside the measured width: {max_x}"
        );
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
        let region = cache.get(&mut atlas, &font, 0, 'A', false, false).unwrap();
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
    fn render_line_matches_the_measured_cell_and_carries_color() {
        let font = Font::from_bytes(&font::tests::tiny_font_bytes()).unwrap();
        let color = Color::rgb(0x123456);
        let image = font.render_line("AA", 8, false, color);
        let measured = measure(Some(&font), "AA", TextStyle::default());
        assert_eq!(image.width(), measured.width as u32);
        assert_eq!(image.height(), measured.height as u32);
        let mut painted = 0;
        for pixel in image.rgba().chunks(4) {
            if pixel[3] > 0 {
                painted += 1;
                assert_eq!(&pixel[..3], &[color.r, color.g, color.b]);
            }
        }
        assert!(painted > 0);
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
