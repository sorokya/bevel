//! Original artwork for the wizard, drawn from primitives at build start: the 48×48 banner
//! glyphs, the three Setup Type symbols, the feature tree's drive glyphs and the caption
//! icon. No installer product's bitmap, icon or logo is copied.

use bevel::{Color, Image, ImageList};

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const BLUE: Color = Color::rgb(0x24559b);
const LIGHT_BLUE: Color = Color::rgb(0x7aa7dd);
const PALE: Color = Color::rgb(0xd6e4f5);
const SILVER: Color = Color::rgb(0xc8c8c8);
const GRAY: Color = Color::rgb(0x808080);
const GOLD: Color = Color::rgb(0xd8a820);
const GREEN: Color = Color::rgb(0x2f7f3f);
const RED: Color = Color::rgb(0xc02020);
const SKIN: Color = Color::rgb(0xf0c8a0);

/// One of the 48×48 glyphs in an interior page's white banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Banner {
    License,
    Customer,
    SetupType,
    Custom,
    Ready,
    Installing,
}

/// A fixed-size RGBA scratch image.
struct Bitmap {
    width: i32,
    height: i32,
    pixels: Vec<Color>,
}

impl Bitmap {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            pixels: vec![CLEAR; (width * height) as usize],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.pixels[(y * self.width + x) as usize] = color;
        }
    }

    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        for py in y..y + height {
            for px in x..x + width {
                self.set(px, py, color);
            }
        }
    }

    fn frame(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        self.fill(x, y, width, 1, color);
        self.fill(x, y + height - 1, width, 1, color);
        self.fill(x, y, 1, height, color);
        self.fill(x + width - 1, y, 1, height, color);
    }

    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Color) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let mut error = dx + dy;
        loop {
            self.set(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * error;
            if e2 >= dy {
                error += dy;
                x0 += sx;
            }
            if e2 <= dx {
                error += dx;
                y0 += sy;
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, radius: i32, color: Color) {
        for y in cy - radius..=cy + radius {
            for x in cx - radius..=cx + radius {
                if (x - cx).pow(2) + (y - cy).pow(2) <= radius * radius {
                    self.set(x, y, color);
                }
            }
        }
    }

    fn image(self) -> Image {
        let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
        for color in self.pixels {
            rgba.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }
        Image::from_rgba(self.width as u32, self.height as u32, rgba)
            .expect("the glyph's pixel count matches its size")
    }
}

/// A 48×48 banner glyph.
pub fn banner(kind: Banner) -> Image {
    let mut b = Bitmap::new(48, 48);
    match kind {
        Banner::License => {
            b.fill(9, 5, 27, 38, WHITE);
            b.frame(9, 5, 27, 38, INK);
            b.fill(10, 6, 25, 4, PALE);
            for y in [15, 20, 25, 30, 35] {
                b.fill(13, y, 19, 2, SILVER);
            }
            b.disc(33, 34, 8, GOLD);
            b.disc(33, 34, 5, PALE);
            b.fill(29, 40, 3, 6, RED);
            b.fill(35, 40, 3, 6, RED);
        }
        Banner::Customer => {
            b.disc(24, 42, 18, BLUE);
            b.disc(24, 16, 9, SKIN);
            b.fill(15, 9, 18, 5, INK);
            b.fill(20, 30, 8, 3, GOLD);
        }
        Banner::SetupType => {
            for (i, color) in [PALE, LIGHT_BLUE, BLUE].into_iter().enumerate() {
                let y = 14 + i as i32 * 9;
                b.disc(13, y, 4, color);
                b.disc(35, y, 4, color);
                b.fill(13, y - 4, 23, 9, color);
                b.line(13, y - 4, 35, y - 4, INK);
                b.line(13, y + 4, 35, y + 4, INK);
            }
        }
        Banner::Custom => {
            b.fill(8, 19, 32, 19, BLUE);
            b.frame(8, 19, 32, 19, INK);
            b.fill(8, 15, 32, 6, LIGHT_BLUE);
            b.frame(19, 9, 10, 7, INK);
            b.fill(23, 24, 3, 4, GOLD);
            b.line(11, 34, 37, 34, PALE);
        }
        Banner::Ready => {
            b.fill(9, 17, 23, 22, PALE);
            b.frame(9, 17, 23, 22, BLUE);
            b.line(9, 22, 32, 22, BLUE);
            b.line(14, 22, 14, 17, BLUE);
            b.line(27, 22, 27, 17, BLUE);
            b.line(31, 30, 41, 30, INK);
            b.line(36, 25, 41, 30, INK);
            b.line(36, 35, 41, 30, INK);
        }
        Banner::Installing => {
            for i in 0..8 {
                let (dx, dy) = match i {
                    0 => (0, -15),
                    1 => (11, -11),
                    2 => (15, 0),
                    3 => (11, 11),
                    4 => (0, 15),
                    5 => (-11, 11),
                    6 => (-15, 0),
                    _ => (-11, -11),
                };
                b.fill(23 + dx, 22 + dy, 3, 3, BLUE);
            }
            b.disc(24, 22, 12, BLUE);
            b.disc(24, 22, 5, WHITE);
            b.fill(10, 41, 28, 3, SILVER);
            b.fill(10, 41, 18, 3, GREEN);
        }
    }
    b.image()
}

/// One of the 32×32 Setup Type option symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Option {
    Typical,
    Complete,
    Custom,
}

pub fn setup_type(kind: Option) -> Image {
    let mut b = Bitmap::new(32, 32);
    match kind {
        Option::Typical => {
            b.fill(3, 3, 26, 19, PALE);
            b.frame(3, 3, 26, 19, BLUE);
            b.fill(6, 6, 20, 13, LIGHT_BLUE);
            b.fill(14, 22, 4, 5, GRAY);
            b.fill(9, 27, 14, 2, INK);
        }
        Option::Complete => {
            for (i, color) in [PALE, LIGHT_BLUE, BLUE].into_iter().enumerate() {
                let y = 9 + i as i32 * 7;
                b.disc(7, y, 3, color);
                b.disc(25, y, 3, color);
                b.fill(7, y - 3, 19, 7, color);
                b.line(7, y - 3, 25, y - 3, INK);
                b.line(7, y + 3, 25, y + 3, INK);
            }
        }
        Option::Custom => {
            b.fill(4, 12, 24, 14, BLUE);
            b.frame(4, 12, 24, 14, INK);
            b.fill(4, 9, 24, 5, LIGHT_BLUE);
            b.frame(12, 5, 8, 5, INK);
            b.fill(15, 16, 2, 3, GOLD);
            b.line(7, 23, 25, 23, PALE);
        }
    }
    b.image()
}

/// A 16×16 drive, crossed out in red when the feature will not be available.
pub fn drive(available: bool) -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 4, 14, 9, SILVER);
    b.frame(1, 4, 14, 9, INK);
    b.fill(3, 6, 6, 1, INK);
    b.fill(11, 7, 2, 1, if available { GREEN } else { GRAY });
    b.fill(2, 12, 12, 1, GRAY);
    if !available {
        b.line(3, 2, 13, 14, RED);
        b.line(13, 2, 3, 14, RED);
    }
    b.image()
}

/// A 16×16 drive with two stacked sub-items, for a feature that has subfeatures.
pub fn drive_stack() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 7, 12, 7, SILVER);
    b.frame(1, 7, 12, 7, INK);
    b.fill(3, 9, 5, 1, INK);
    b.fill(10, 10, 2, 1, GREEN);
    b.fill(8, 3, 6, 4, LIGHT_BLUE);
    b.frame(8, 3, 6, 4, INK);
    b.fill(10, 1, 5, 4, PALE);
    b.frame(10, 1, 5, 4, INK);
    b.image()
}

/// The tree's image list: a normal drive, an unavailable one, then a drive with sub-items.
pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    list.add(&drive(true));
    list.add(&drive(false));
    list.add(&drive_stack());
    list
}

/// The feature menu's images: install locally, install with subfeatures, not available.
pub fn menu_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    list.add(&drive(true));
    list.add(&drive_stack());
    list.add(&drive(false));
    list
}

/// The Disk Space list's drive icon.
pub fn drive_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    list.add(&drive(true));
    list
}

/// The form's 16×16 caption icon: a small original package.
pub fn app_icon() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 4, 12, 10, BLUE);
    b.frame(2, 4, 12, 10, INK);
    b.fill(7, 4, 2, 10, PALE);
    b.fill(2, 8, 12, 2, PALE);
    b.set(8, 9, GOLD);
    b.image()
}
