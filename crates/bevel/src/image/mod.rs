//! Images (DESIGN.md §6.3): decoded once into RGBA, copied into the texture atlas the first
//! time they are drawn, and shared cheaply between widgets.

mod bmp;

use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering},
};

use crate::{
    color::Color,
    error::{Error, ErrorKind},
    geometry::{Rect, Size},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A picture: RGBA pixels with straight alpha, in sRGB. Cloning shares the pixels.
#[derive(Clone)]
pub struct Image(Arc<ImageData>);

struct ImageData {
    /// Identifies the pixels in the atlas cache.
    id: u64,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    /// The mask drawn twice, offset, for the disabled look; made on first use.
    disabled: OnceLock<Image>,
    /// Every opaque pixel white, for blending a selected icon; made on first use.
    silhouette: OnceLock<Image>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("width", &self.0.width)
            .field("height", &self.0.height)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Image {
    /// Images are equal when they share the same pixels.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Image {
    /// An image from tightly packed RGBA rows, top row first.
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, Error> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(rgba.len()) {
            return Err(Error::new(
                ErrorKind::Image,
                format!("{} bytes are not a {width}×{height} RGBA image", rgba.len()),
            ));
        }
        Ok(Self::new(width, height, rgba))
    }

    fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self(Arc::new(ImageData {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            rgba,
            disabled: OnceLock::new(),
            silhouette: OnceLock::new(),
        }))
    }

    /// A plain square color swatch: `color` filled inside a one-pixel `border`.
    ///
    /// `size` is clamped to at least 3 so the border can surround the fill. Callers
    /// pass the text color of the place the swatch is drawn in (black on light
    /// schemes, light on dark schemes), the same as the property grid's color rows.
    pub fn color_swatch(color: Color, border: Color, size: u32) -> Self {
        let size = size.max(3);
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for y in 0..size {
            for x in 0..size {
                let edge = x == 0 || y == 0 || x == size - 1 || y == size - 1;
                let c = if edge { border } else { color };
                rgba.extend_from_slice(&[c.r, c.g, c.b, 255]);
            }
        }
        Self::new(size, size, rgba)
    }

    /// Decodes a PNG file (any color type and depth; 16-bit channels are cut to 8).
    pub fn from_png(bytes: &[u8]) -> Result<Self, Error> {
        let fail = |e: png::DecodingError| Error::with_source(ErrorKind::Image, "bad PNG", e);
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(fail)?;
        let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut buffer).map_err(fail)?;
        buffer.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::Rgb => buffer
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 0xff])
                .collect(),
            png::ColorType::Grayscale => buffer.iter().flat_map(|&v| [v, v, v, 0xff]).collect(),
            png::ColorType::GrayscaleAlpha => buffer
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            png::ColorType::Indexed => {
                return Err(Error::new(ErrorKind::Image, "PNG palette not expanded"));
            }
        };
        Self::from_rgba(info.width, info.height, rgba)
    }

    /// Decodes a Windows bitmap (`.bmp`): 1, 4, 8, 16, 24 or 32 bits per pixel,
    /// uncompressed, RLE or bit fields.
    pub fn from_bmp(bytes: &[u8]) -> Result<Self, Error> {
        let (width, height, rgba) =
            bmp::decode(bytes).map_err(|e| Error::new(ErrorKind::Image, e))?;
        Ok(Self::new(width, height, rgba))
    }

    /// Decodes a PNG or BMP file, whichever `bytes` is.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.starts_with(b"\x89PNG") {
            Self::from_png(bytes)
        } else if bytes.starts_with(b"BM") {
            Self::from_bmp(bytes)
        } else {
            Err(Error::new(ErrorKind::Image, "neither a PNG nor a BMP file"))
        }
    }

    /// The same picture with every pixel of `key` transparent (a transparent color, as
    /// `TBitmap.TransparentColor` and `TImageList.AddMasked` use).
    pub fn with_color_key(&self, key: Color) -> Self {
        let mut rgba = self.0.rgba.clone();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            if pixel[..3] == [key.r, key.g, key.b] {
                pixel.copy_from_slice(&[0; 4]);
            }
        }
        Self::new(self.0.width, self.0.height, rgba)
    }

    /// The same picture with its bottom-left pixel's color transparent, VCL's automatic
    /// transparent color (`tmAuto`).
    pub fn with_auto_color_key(&self) -> Self {
        let key = self.pixel(0, self.0.height - 1);
        self.with_color_key(key)
    }

    /// The image's width in pixels.
    pub fn width(&self) -> u32 {
        self.0.width
    }

    /// The image's height in pixels.
    pub fn height(&self) -> u32 {
        self.0.height
    }

    /// The image's size in pixels.
    pub fn size(&self) -> Size {
        Size::new(self.0.width as i32, self.0.height as i32)
    }

    /// The RGBA pixels, top row first.
    pub fn rgba(&self) -> &[u8] {
        &self.0.rgba
    }

    /// The color at (`x`, `y`). Panics outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Color {
        assert!(
            x < self.0.width && y < self.0.height,
            "pixel outside the image"
        );
        let at = ((y * self.0.width + x) * 4) as usize;
        let p = &self.0.rgba[at..at + 4];
        Color::new(p[0], p[1], p[2], p[3])
    }

    /// A copy of the part of the image inside `rect` (clipped to the image).
    pub fn crop(&self, rect: Rect) -> Option<Self> {
        let x0 = rect.x.max(0) as u32;
        let y0 = rect.y.max(0) as u32;
        let x1 = (rect.right().max(0) as u32).min(self.0.width);
        let y1 = (rect.bottom().max(0) as u32).min(self.0.height);
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let mut rgba = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for y in y0..y1 {
            let start = ((y * self.0.width + x0) * 4) as usize;
            rgba.extend_from_slice(&self.0.rgba[start..start + ((x1 - x0) * 4) as usize]);
        }
        Some(Self::new(x1 - x0, y1 - y0, rgba))
    }

    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    /// Every opaque pixel as white, the rest transparent: drawn over an icon in the
    /// highlight color at half strength, it is the selected look (`ILD_BLEND50`).
    pub(crate) fn silhouette(&self) -> &Image {
        self.0.silhouette.get_or_init(|| {
            let rgba = self
                .0
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| if p[3] >= 0x80 { [0xff; 4] } else { [0; 4] })
                .collect();
            Self::new(self.0.width, self.0.height, rgba)
        })
    }

    /// The pixels the disabled look draws: every opaque pixel that is not white, as white,
    /// the rest transparent. Painted in the highlight color 1 px down and right, then in the
    /// shadow color on top, this is the embossed look of Win2000 disabled toolbar buttons
    /// (comctl32's `TOOLBAR_DrawMasked`, VCL's `TCustomImageList.DoDraw`).
    pub(crate) fn disabled_mask(&self) -> &Image {
        self.0.disabled.get_or_init(|| {
            let rgba = self
                .0
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| {
                    let shows = p[3] >= 0x80 && p[..3] != [0xff; 3];
                    if shows { [0xff; 4] } else { [0; 4] }
                })
                .collect();
            Self::new(self.0.width, self.0.height, rgba)
        })
    }
}

/// A strip of same-sized images addressed by index (VCL's `TImageList`), shared by toolbars,
/// list views and tree views. Cloning shares the pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageList {
    size: Size,
    images: Vec<Image>,
}

impl ImageList {
    /// An empty list of `width × height` images (VCL's default is 16×16).
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            size: Size::new(width as i32, height as i32),
            images: Vec::new(),
        }
    }

    /// Adds one image, cut or padded with transparency to the list's size. Returns its
    /// index.
    pub fn add(&mut self, image: &Image) -> usize {
        self.push(image.clone())
    }

    /// Adds an owned image, cut or padded with transparency to the list's size, and returns
    /// its index. The index is usable immediately, for example with
    /// [`TreeView::set_node_image`](crate::TreeView::set_node_image) or
    /// [`Grid::set_cell_image`](crate::Grid::set_cell_image), without rebuilding the list.
    pub fn push(&mut self, image: Image) -> usize {
        let fitted = if image.size() == self.size {
            image
        } else {
            let (w, h) = (self.size.width as u32, self.size.height as u32);
            let mut rgba = vec![0; (w * h * 4) as usize];
            for y in 0..h.min(image.height()) {
                let n = (w.min(image.width()) * 4) as usize;
                let from = (y * image.width() * 4) as usize;
                let to = (y * w * 4) as usize;
                rgba[to..to + n].copy_from_slice(&image.rgba()[from..from + n]);
            }
            Image::new(w, h, rgba)
        };
        self.images.push(fitted);
        self.images.len() - 1
    }

    /// Replaces the image at `index` with `image`, cut or padded to the list's size.
    /// Returns whether `index` existed. The index stays valid for existing rows.
    pub fn set(&mut self, index: usize, image: Image) -> bool {
        let Some(slot) = self.images.get_mut(index) else {
            return false;
        };
        *slot = if image.size() == self.size {
            image
        } else {
            let (w, h) = (self.size.width as u32, self.size.height as u32);
            let mut rgba = vec![0; (w * h * 4) as usize];
            for y in 0..h.min(image.height()) {
                let n = (w.min(image.width()) * 4) as usize;
                let from = (y * image.width() * 4) as usize;
                let to = (y * w * 4) as usize;
                rgba[to..to + n].copy_from_slice(&image.rgba()[from..from + n]);
            }
            Image::new(w, h, rgba)
        };
        true
    }

    /// Adds every image of a horizontal strip, left to right (as `TImageList.Add` does with
    /// a wide bitmap). Returns the index of the first.
    pub fn add_strip(&mut self, strip: &Image) -> usize {
        let first = self.images.len();
        let width = self.size.width;
        let count = (strip.width() as i32 / width).max(1);
        for i in 0..count {
            let rect = Rect::new(i * width, 0, width, self.size.height);
            if let Some(part) = strip.crop(rect) {
                self.add(&part);
            }
        }
        first
    }

    /// How many images the list holds.
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Whether the list holds no images.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// The size of every image.
    pub fn image_size(&self) -> Size {
        self.size
    }

    /// The image at `index`, if the list is that long.
    pub fn get(&self, index: usize) -> Option<&Image> {
        self.images.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker(width: u32, height: u32) -> Image {
        let rgba = (0..width * height)
            .flat_map(|i| {
                let (x, y) = (i % width, i / width);
                if (x + y) % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [255, 255, 255, 255]
                }
            })
            .collect();
        Image::from_rgba(width, height, rgba).unwrap()
    }

    #[test]
    fn color_keys() {
        let image = checker(4, 2);
        let keyed = image.with_color_key(Color::rgb(0xffffff));
        assert_eq!(keyed.pixel(1, 0).a, 0);
        assert_eq!(keyed.pixel(0, 0), Color::rgb(0xff0000));
        // Bottom-left (0, 1) is white.
        assert_eq!(image.with_auto_color_key().pixel(1, 0).a, 0);
        assert_ne!(keyed.id(), image.id());
    }

    #[test]
    fn strips_split_into_the_list() {
        let mut list = ImageList::new(2, 2);
        assert_eq!(list.add_strip(&checker(6, 2)), 0);
        assert_eq!(list.len(), 3);
        assert_eq!(list.get(1).unwrap().size(), Size::new(2, 2));
        // A smaller image is padded with transparency.
        let index = list.add(&checker(1, 1));
        assert_eq!(list.get(index).unwrap().pixel(1, 1).a, 0);
    }

    #[test]
    fn push_returns_the_new_index_immediately() {
        let mut list = ImageList::new(4, 4);
        let image = checker(4, 4);
        let index = list.push(image.clone());
        assert_eq!(index, 0);
        assert_eq!(list.get(index), Some(&image));
        let second = list.push(checker(2, 2));
        assert_eq!(second, 1);
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn the_disabled_mask_drops_white_and_transparent_pixels() {
        let mask = checker(2, 1).disabled_mask().clone();
        assert_eq!(mask.pixel(0, 0), Color::rgb(0xffffff));
        assert_eq!(mask.pixel(1, 0).a, 0);
    }

    #[test]
    fn color_swatch_is_a_plain_fill_with_a_one_pixel_border() {
        let border = Color::rgb(0x101010);
        let black = Image::color_swatch(Color::rgb(0x000000), border, 14);
        assert_eq!(black.size(), Size::new(14, 14));
        for y in 0..14 {
            for x in 0..14 {
                let edge = x == 0 || y == 0 || x == 13 || y == 13;
                let expected = if edge { border } else { Color::rgb(0x000000) };
                assert_eq!(black.pixel(x, y), expected, "black swatch pixel ({x}, {y})");
            }
        }
        let white = Image::color_swatch(Color::rgb(0xffffff), border, 14);
        assert_eq!(white.pixel(0, 0), border);
        assert_eq!(white.pixel(1, 1), Color::rgb(0xffffff));
        let light = Color::rgb(0xe6e6e6);
        let red = Image::color_swatch(Color::rgb(0xff0000), light, 14);
        assert_eq!(red.pixel(0, 0), light);
        assert_eq!(red.pixel(1, 1), Color::rgb(0xff0000));
        assert_eq!(
            Image::color_swatch(Color::rgb(0x123456), border, 1).size(),
            Size::new(3, 3)
        );
    }

    #[test]
    fn png_round_trip() {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
        }
        let image = Image::from_bytes(&bytes).unwrap();
        assert_eq!(image.pixel(1, 0), Color::new(4, 5, 6, 255));
        assert!(Image::from_bytes(b"GIF89a").is_err());
        assert!(Image::from_rgba(2, 2, vec![0; 3]).is_err());
    }
    #[test]
    fn set_replaces_an_image_in_place_keeping_its_index() {
        let red = Image::from_rgba(2, 2, [255, 0, 0, 255].repeat(4)).expect("2x2 red");
        let blue = Image::from_rgba(2, 2, [0, 0, 255, 255].repeat(4)).expect("2x2 blue");
        let mut list = ImageList::new(2, 2);
        let index = list.push(red.clone());
        assert_eq!(index, 0);
        assert!(list.set(index, blue.clone()));
        assert_eq!(list.get(index), Some(&blue));
        assert!(!list.set(5, red));
    }
}
