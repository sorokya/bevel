//! Original 16×16 application icons for the examples.
//!
//! Every icon is drawn here from flat primitives: a one-pixel dark outline, flat fills and a
//! light edge from the top-left, in the 2002 Win32/VCL style. No Microsoft, Borland or other
//! product icon is copied. `bevel` doubles the art to 32×32 for the OS window icon (taskbar
//! and Alt+Tab), so one set serves both places.
//!
//! Examples include this module with `#[path = "../../shared/app_icons.rs"] mod app_icons;`.

#![allow(dead_code)] // Each example uses only its own icon.

use bevel::{Color, Image};

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const PALE: Color = Color::rgb(0xe8f0fa);
const BLUE: Color = Color::rgb(0x2a5fa8);
const LIGHT_BLUE: Color = Color::rgb(0x7fb4e8);
const NAVY: Color = Color::rgb(0x14366e);
const GOLD: Color = Color::rgb(0xd8b048);
const LIGHT_GOLD: Color = Color::rgb(0xf4dc92);
const GREEN: Color = Color::rgb(0x3f8a3f);
const LIGHT_GREEN: Color = Color::rgb(0x8cc86a);
const RED: Color = Color::rgb(0xb03030);
const GRAY: Color = Color::rgb(0x9098a0);
const SILVER: Color = Color::rgb(0xd0d4d8);
const BROWN: Color = Color::rgb(0x8a6a40);
const TAN: Color = Color::rgb(0xe8d8b0);

/// A fixed-size RGBA scratch image.
pub struct Bitmap {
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

    fn image(&self) -> Image {
        let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
        for color in &self.pixels {
            rgba.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }
        Image::from_rgba(self.width as u32, self.height as u32, rgba).expect("the icon is RGBA")
    }
}

/// A framed application window: dark outline, light left/top edge, blue caption and white
/// client area.
fn window(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32) {
    b.fill(x, y, width, height, WHITE);
    b.fill(x, y, width, 4, BLUE);
    b.fill(x, y, width, 1, LIGHT_BLUE);
    b.set(x, y, INK);
    b.frame(x, y, width, height, INK);
}

/// Hello: a speech bubble with two bright dots, suggesting a conversation.
pub fn hello() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 3, 12, 8, LIGHT_BLUE);
    b.frame(2, 3, 12, 8, INK);
    b.fill(2, 3, 12, 1, WHITE);
    b.fill(4, 10, 3, 1, LIGHT_BLUE);
    b.fill(4, 11, 2, 1, LIGHT_BLUE);
    b.set(4, 12, LIGHT_BLUE);
    b.frame(4, 10, 3, 3, INK);
    b.fill(4, 10, 3, 1, LIGHT_BLUE);
    b.set(4, 11, LIGHT_BLUE);
    b.fill(5, 6, 2, 2, BLUE);
    b.fill(9, 6, 2, 2, BLUE);
    b.image()
}

/// Gallery: a small landscape in a gold frame.
pub fn gallery() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 2, 14, 11, GOLD);
    b.fill(2, 3, 12, 9, LIGHT_BLUE);
    b.fill(2, 7, 12, 5, LIGHT_GREEN);
    b.fill(3, 8, 12, 4, GREEN);
    b.fill(10, 4, 2, 2, LIGHT_GOLD);
    b.fill(4, 6, 1, 2, WHITE);
    b.fill(5, 5, 1, 3, WHITE);
    b.fill(6, 6, 1, 2, WHITE);
    b.frame(1, 2, 14, 11, INK);
    b.fill(3, 13, 10, 1, BROWN);
    b.fill(5, 14, 6, 1, INK);
    b.image()
}

/// Explorer: a folder with a blue title strip, as the file browser shows folders.
pub fn explorer() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 4, 6, 2, GOLD);
    b.fill(1, 5, 14, 9, GOLD);
    b.fill(2, 6, 12, 7, LIGHT_GOLD);
    b.fill(2, 7, 12, 2, BLUE);
    b.fill(3, 10, 3, 2, WHITE);
    b.fill(7, 10, 3, 2, WHITE);
    b.fill(11, 10, 2, 2, WHITE);
    b.frame(1, 5, 14, 9, INK);
    b.fill(1, 4, 6, 1, INK);
    b.image()
}

/// Mapper: a folded map with a green landmass and a red route.
pub fn mapper() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 3, 14, 10, TAN);
    b.fill(2, 4, 12, 8, PALE);
    b.fill(3, 6, 4, 4, LIGHT_GREEN);
    b.fill(9, 5, 3, 5, LIGHT_GREEN);
    b.line(4, 11, 7, 8, RED);
    b.line(7, 8, 11, 9, RED);
    b.set(7, 7, RED);
    b.set(7, 8, RED);
    b.frame(1, 3, 14, 10, INK);
    b.fill(5, 3, 1, 10, BROWN);
    b.fill(10, 3, 1, 10, BROWN);
    b.image()
}

/// Appearance: a window with three color swatches and a brush.
pub fn appearance() -> Image {
    let mut b = Bitmap::new(16, 16);
    window(&mut b, 1, 2, 12, 11);
    b.fill(2, 7, 3, 3, RED);
    b.fill(5, 7, 3, 3, GREEN);
    b.fill(8, 7, 3, 3, BLUE);
    b.fill(11, 10, 1, 3, BROWN);
    b.fill(10, 12, 2, 1, GOLD);
    b.fill(11, 9, 1, 1, SILVER);
    b.image()
}

/// IDE: a blue window with a gold gear, the build tool.
pub fn ide() -> Image {
    let mut b = Bitmap::new(16, 16);
    window(&mut b, 1, 1, 11, 11);
    b.fill(2, 7, 3, 1, BLUE);
    b.fill(2, 9, 5, 1, GRAY);
    b.fill(9, 6, 5, 5, GOLD);
    b.fill(10, 7, 3, 3, LIGHT_GOLD);
    b.set(11, 8, INK);
    b.frame(9, 6, 5, 5, INK);
    b.fill(9, 4, 2, 2, GOLD);
    b.fill(12, 4, 2, 2, GOLD);
    b.fill(9, 11, 2, 2, GOLD);
    b.fill(12, 11, 2, 2, GOLD);
    b.frame(9, 4, 2, 2, INK);
    b.frame(12, 4, 2, 2, INK);
    b.frame(9, 11, 2, 2, INK);
    b.frame(12, 11, 2, 2, INK);
    b.image()
}

/// Workbench: a rounded blue window with a small wrench.
pub fn workbench() -> Image {
    let mut b = Bitmap::new(16, 16);
    window(&mut b, 1, 2, 12, 11);
    b.fill(2, 7, 4, 1, GRAY);
    b.fill(2, 9, 4, 1, BLUE);
    b.fill(8, 7, 2, 2, SILVER);
    b.fill(10, 9, 2, 2, SILVER);
    b.fill(7, 11, 2, 2, GRAY);
    b.fill(9, 7, 1, 1, WHITE);
    b.frame(7, 6, 4, 5, INK);
    b.set(10, 7, INK);
    b.set(11, 8, INK);
    b.set(8, 10, INK);
    b.set(7, 11, INK);
    b.image()
}

/// Data Desk: a table sheet with a header row and grid lines.
pub fn datadesk() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 2, 14, 12, WHITE);
    b.fill(1, 2, 14, 3, BLUE);
    b.fill(2, 2, 12, 1, LIGHT_BLUE);
    b.fill(2, 6, 12, 1, GRAY);
    b.fill(5, 5, 1, 9, GRAY);
    b.fill(9, 5, 1, 9, GRAY);
    b.fill(2, 9, 3, 1, SILVER);
    b.fill(6, 9, 3, 1, SILVER);
    b.fill(10, 9, 3, 1, SILVER);
    b.fill(2, 12, 12, 1, SILVER);
    b.frame(1, 2, 14, 12, INK);
    b.image()
}

/// Help: an open blue book with white pages and a red bookmark.
pub fn helpview() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 3, 6, 10, BLUE);
    b.fill(9, 3, 6, 10, BLUE);
    b.fill(2, 4, 5, 8, PALE);
    b.fill(9, 4, 5, 8, PALE);
    b.fill(7, 3, 2, 10, NAVY);
    b.fill(3, 6, 3, 1, GRAY);
    b.fill(3, 8, 3, 1, GRAY);
    b.fill(10, 6, 3, 1, GRAY);
    b.fill(10, 8, 3, 1, GRAY);
    b.fill(2, 12, 12, 1, NAVY);
    b.frame(1, 3, 6, 10, INK);
    b.frame(9, 3, 6, 10, INK);
    b.fill(4, 3, 1, 4, RED);
    b.image()
}

/// Write: a white page with blue lines and a gold pencil.
pub fn writepad() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 1, 10, 14, WHITE);
    b.frame(2, 1, 10, 14, INK);
    b.fill(4, 4, 6, 1, GRAY);
    b.fill(4, 6, 6, 1, GRAY);
    b.fill(4, 8, 4, 1, GRAY);
    b.fill(11, 3, 2, 10, GOLD);
    b.fill(11, 3, 1, 10, LIGHT_GOLD);
    b.frame(11, 3, 2, 10, INK);
    b.set(11, 12, TAN);
    b.set(12, 12, TAN);
    b.set(11, 13, INK);
    b.image()
}

/// Resource Editor: a window with three resource blocks.
pub fn resedit() -> Image {
    let mut b = Bitmap::new(16, 16);
    window(&mut b, 1, 1, 14, 12);
    b.fill(3, 7, 3, 3, BLUE);
    b.fill(7, 7, 3, 3, GOLD);
    b.fill(11, 7, 2, 3, GREEN);
    b.fill(3, 11, 10, 1, SILVER);
    b.image()
}

/// Spy: a magnifier over a tiny window.
pub fn spy() -> Image {
    let mut b = Bitmap::new(16, 16);
    window(&mut b, 1, 1, 9, 8);
    b.fill(9, 7, 4, 4, PALE);
    b.frame(9, 7, 4, 4, INK);
    b.fill(10, 8, 2, 2, LIGHT_BLUE);
    b.line(12, 10, 14, 12, INK);
    b.line(13, 10, 15, 12, INK);
    b.line(12, 11, 14, 13, INK);
    b.fill(13, 11, 2, 2, BROWN);
    b.image()
}

/// Notebook: a stack of note pages with a spiral binding.
pub fn notebook() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(3, 1, 10, 13, WHITE);
    b.fill(3, 1, 10, 2, LIGHT_GOLD);
    b.frame(3, 1, 10, 13, INK);
    b.fill(5, 4, 6, 1, GRAY);
    b.fill(5, 6, 6, 1, GRAY);
    b.fill(5, 8, 4, 1, GRAY);
    b.fill(5, 10, 6, 1, GRAY);
    b.fill(1, 3, 2, 1, GRAY);
    b.fill(1, 6, 2, 1, GRAY);
    b.fill(1, 9, 2, 1, GRAY);
    b.fill(1, 12, 2, 1, GRAY);
    b.frame(1, 3, 2, 1, INK);
    b.frame(1, 6, 2, 1, INK);
    b.frame(1, 9, 2, 1, INK);
    b.frame(1, 12, 2, 1, INK);
    b.image()
}

/// Mail: a sealed envelope.
pub fn mail() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 4, 14, 9, WHITE);
    b.frame(1, 4, 14, 9, INK);
    b.line(2, 5, 7, 9, GRAY);
    b.line(14, 5, 9, 9, GRAY);
    b.fill(1, 4, 14, 1, LIGHT_BLUE);
    b.fill(8, 10, 4, 3, RED);
    b.frame(8, 10, 4, 3, INK);
    b.image()
}

/// Reports: a bar chart on a white sheet.
pub fn reports() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 1, 12, 14, WHITE);
    b.frame(2, 1, 12, 14, INK);
    b.fill(4, 10, 2, 3, BLUE);
    b.fill(7, 7, 2, 6, GREEN);
    b.fill(10, 5, 2, 8, GOLD);
    b.fill(4, 11, 8, 1, GRAY);
    b.image()
}
