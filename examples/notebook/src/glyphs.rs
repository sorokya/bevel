//! Original 16×16 glyphs for the notebook's standard toolbar, drawn from primitives in
//! code. No product artwork is copied: these are plain symbols at the roles a 2002 editor's
//! toolbar had.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const CUT: usize = 3;
    pub const COPY: usize = 4;
    pub const PASTE: usize = 5;
    pub const CASCADE: usize = 6;
    pub const TILE_HORIZONTAL: usize = 7;
    pub const TILE_VERTICAL: usize = 8;
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const SILVER: Color = Color::rgb(0xc8c8c8);
const GRAY: Color = Color::rgb(0x808080);
const BLUE: Color = Color::rgb(0x0a3f8f);
const LIGHT_BLUE: Color = Color::rgb(0xa6caf0);
const GOLD: Color = Color::rgb(0xd8b040);
const RED: Color = Color::rgb(0xc02020);

/// A 16×16 RGBA scratch image.
struct Glyph {
    pixels: [Color; 16 * 16],
}

impl Glyph {
    fn new() -> Self {
        Self {
            pixels: [CLEAR; 16 * 16],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if (0..16).contains(&x) && (0..16).contains(&y) {
            self.pixels[(y * 16 + x) as usize] = color;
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
        Image::from_rgba(16, 16, rgba).expect("the glyph's pixel count matches its size")
    }
}

/// The toolbar's images, in [`icon`] order.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        new_page(),
        open_folder(),
        save_disk(),
        cut(),
        copy(),
        paste(),
        cascade(),
        tile(true),
        tile(false),
    ] {
        list.add(&glyph);
    }
    list
}

fn new_page() -> Image {
    let mut g = Glyph::new();
    g.fill(4, 2, 8, 12, WHITE);
    g.frame(4, 2, 8, 12, INK);
    // The folded top-right corner.
    g.fill(9, 2, 3, 1, SILVER);
    g.fill(10, 3, 2, 1, SILVER);
    g.set(11, 2, INK);
    g.set(11, 3, INK);
    for y in [7, 9, 11] {
        g.fill(6, y, 4, 1, GRAY);
    }
    g.image()
}

fn open_folder() -> Image {
    let mut g = Glyph::new();
    // The label tab and the folder's back, then the open front.
    g.fill(2, 4, 5, 3, GOLD);
    g.frame(2, 4, 5, 3, INK);
    g.fill(2, 6, 11, 7, GOLD);
    g.frame(2, 6, 11, 7, INK);
    g.fill(4, 8, 10, 5, WHITE);
    g.frame(4, 8, 10, 5, INK);
    g.fill(5, 9, 8, 1, LIGHT_BLUE);
    g.image()
}

fn save_disk() -> Image {
    let mut g = Glyph::new();
    g.fill(2, 2, 12, 12, BLUE);
    g.frame(2, 2, 12, 12, INK);
    // The shutter and the label.
    g.fill(6, 2, 5, 4, SILVER);
    g.frame(6, 2, 5, 4, INK);
    g.fill(7, 3, 2, 3, INK);
    g.fill(4, 8, 8, 5, WHITE);
    g.frame(4, 8, 8, 5, INK);
    g.fill(5, 9, 6, 1, GRAY);
    g.fill(5, 11, 4, 1, GRAY);
    g.image()
}

fn cut() -> Image {
    let mut g = Glyph::new();
    // Two crossed blades with red handles.
    g.line(4, 3, 11, 11, INK);
    g.line(12, 3, 5, 11, INK);
    g.line(4, 4, 10, 11, SILVER);
    g.line(11, 4, 6, 11, SILVER);
    g.disc(4, 12, 2, RED);
    g.disc(4, 12, 1, WHITE);
    g.disc(12, 12, 2, RED);
    g.disc(12, 12, 1, WHITE);
    g.image()
}

fn copy() -> Image {
    let mut g = Glyph::new();
    g.fill(3, 2, 7, 9, WHITE);
    g.frame(3, 2, 7, 9, INK);
    g.fill(6, 5, 7, 9, WHITE);
    g.frame(6, 5, 7, 9, INK);
    for y in [8, 10, 12] {
        g.fill(8, y, 3, 1, GRAY);
    }
    g.image()
}

fn paste() -> Image {
    let mut g = Glyph::new();
    g.fill(4, 3, 8, 11, WHITE);
    g.frame(4, 3, 8, 11, INK);
    // The clip at the top and the sheet's ruled lines.
    g.fill(6, 1, 4, 3, SILVER);
    g.frame(6, 1, 4, 3, INK);
    g.fill(7, 2, 2, 1, WHITE);
    for y in [7, 9, 11] {
        g.fill(6, y, 4, 1, BLUE);
    }
    g.image()
}

/// Three overlapping document windows, the front one with a blue caption.
fn cascade() -> Image {
    let mut g = Glyph::new();
    for (x, y, width, height) in [(1, 2, 8, 6), (4, 5, 8, 6), (7, 8, 8, 6)] {
        g.fill(x, y, width, height, WHITE);
        g.frame(x, y, width, height, INK);
        g.fill(x + 1, y + 1, width - 2, 2, BLUE);
    }
    g.image()
}

/// One window split into `horizontal` rows or vertical columns.
fn tile(horizontal: bool) -> Image {
    let mut g = Glyph::new();
    g.fill(2, 2, 12, 12, WHITE);
    g.frame(2, 2, 12, 12, INK);
    if horizontal {
        g.fill(3, 8, 10, 1, INK);
        g.fill(3, 3, 10, 2, BLUE);
        g.fill(3, 10, 10, 2, BLUE);
    } else {
        g.fill(8, 3, 1, 10, INK);
        g.fill(3, 3, 2, 10, BLUE);
        g.fill(10, 3, 2, 10, BLUE);
    }
    g.image()
}
