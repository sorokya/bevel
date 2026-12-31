//! Original 16×16 glyphs for the viewer's toolbar and Contents tree, drawn from primitives.
//! No product artwork is copied: they are plain symbols (arrows, a house, a printer, a book,
//! a page) at the roles a 2002 help viewer's buttons and tree had.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const HIDE: usize = 0;
    pub const BACK: usize = 1;
    pub const FORWARD: usize = 2;
    pub const STOP: usize = 3;
    pub const REFRESH: usize = 4;
    pub const HOME: usize = 5;
    pub const PRINT: usize = 6;
    pub const OPTIONS: usize = 7;
}

/// Indices into [`tree_images`].
pub mod tree_icon {
    pub const BOOK_CLOSED: usize = 0;
    pub const BOOK_OPEN: usize = 1;
    pub const PAGE: usize = 2;
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const PAPER: Color = Color::rgb(0xfcfcf4);
const GRAY: Color = Color::rgb(0x808080);
const SILVER: Color = Color::rgb(0xc0c0c0);
const BLUE: Color = Color::rgb(0x0000a0);
const LIGHT_BLUE: Color = Color::rgb(0x80a0e0);
const RED: Color = Color::rgb(0xc00000);
const GREEN: Color = Color::rgb(0x006020);
const YELLOW: Color = Color::rgb(0xf0c040);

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

    fn image(self) -> Image {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for color in self.pixels {
            rgba.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }
        Image::from_rgba(16, 16, rgba).expect("a 16×16 glyph")
    }
}

/// The toolbar's images, in [`icon`] order.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        hide(),
        back(),
        forward(),
        stop(),
        refresh(),
        home(),
        print(),
        options(),
    ] {
        list.add(&glyph.image());
    }
    list
}

/// The Contents tree's images, in [`tree_icon`] order.
pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [book(false), book(true), page()] {
        list.add(&glyph.image());
    }
    list
}

/// A panel split with an arrow pointing into the left side: Hide / Show.
fn hide() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 3, 12, 11, GRAY);
    g.fill(3, 4, 4, 9, LIGHT_BLUE);
    g.fill(8, 4, 5, 9, SILVER);
    g.fill(5, 7, 3, 1, BLUE);
    g.set(5, 6, BLUE);
    g.set(4, 7, BLUE);
    g.set(5, 8, BLUE);
    g
}

/// A left arrow.
fn back() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 7, 10, 2, BLUE);
    for i in 0..4 {
        g.fill(3 + i, 7 - i, 1, 2 + i * 2, BLUE);
    }
    g.fill(3, 7, 1, 2, BLUE);
    g
}

/// A right arrow.
fn forward() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 7, 10, 2, BLUE);
    for i in 0..4 {
        g.fill(12 - i, 7 - i, 1, 2 + i * 2, BLUE);
    }
    g.fill(12, 7, 1, 2, BLUE);
    g
}

/// A red cross: Stop.
fn stop() -> Glyph {
    let mut g = Glyph::new();
    g.line(4, 4, 11, 11, RED);
    g.line(11, 4, 4, 11, RED);
    g.line(4, 5, 10, 11, RED);
    g.line(11, 5, 5, 11, RED);
    g
}

/// Two curved arrows chasing each other: Refresh.
fn refresh() -> Glyph {
    let mut g = Glyph::new();
    // Upper arc, opening to the right.
    for (x, y) in [
        (5, 2),
        (6, 2),
        (7, 2),
        (8, 3),
        (9, 3),
        (10, 4),
        (10, 5),
        (11, 6),
        (11, 7),
    ] {
        g.set(x, y, GREEN);
    }
    g.fill(12, 6, 1, 3, GREEN);
    g.set(9, 4, GREEN);
    g.set(10, 3, GREEN);
    g.set(9, 2, GREEN);
    g.set(10, 5, GREEN);
    g.set(11, 2, GREEN);
    g.set(12, 3, GREEN);
    g.set(13, 4, GREEN);
    // Lower arc, opening to the left.
    for (x, y) in [
        (5, 13),
        (6, 13),
        (7, 13),
        (6, 12),
        (5, 11),
        (4, 10),
        (4, 9),
        (3, 8),
        (3, 7),
    ] {
        g.set(x, y, GREEN);
    }
    g.fill(2, 7, 1, 3, GREEN);
    g.set(2, 12, GREEN);
    g.set(3, 13, GREEN);
    g.set(4, 14, GREEN);
    g.set(5, 14, GREEN);
    g
}

/// A house: Home.
fn home() -> Glyph {
    let mut g = Glyph::new();
    // Roof.
    for i in 0..7 {
        g.fill(8 - i, 2 + i, 1 + i * 2, 1, YELLOW);
    }
    g.fill(2, 9, 12, 1, INK);
    // Walls.
    g.fill(4, 10, 8, 5, PAPER);
    g.frame(4, 10, 8, 5, INK);
    // Door and window.
    g.fill(7, 12, 3, 3, Color::rgb(0x805020));
    g.fill(5, 11, 1, 2, LIGHT_BLUE);
    g.fill(10, 11, 1, 2, LIGHT_BLUE);
    g
}

/// A small printer: Print.
fn print() -> Glyph {
    let mut g = Glyph::new();
    // Paper entering the top.
    g.fill(5, 1, 7, 5, WHITE);
    g.frame(5, 1, 7, 5, INK);
    g.fill(7, 2, 3, 1, GRAY);
    g.fill(7, 4, 3, 1, GRAY);
    // Body.
    g.fill(2, 6, 12, 6, SILVER);
    g.frame(2, 6, 12, 6, INK);
    g.fill(4, 8, 2, 2, GREEN);
    // Paper coming out.
    g.fill(4, 11, 8, 4, WHITE);
    g.frame(4, 11, 8, 4, INK);
    g.fill(6, 13, 4, 1, GRAY);
    g
}

/// Three sliders: Options.
fn options() -> Glyph {
    let mut g = Glyph::new();
    for (y, knob) in [(4, 6), (8, 10), (12, 4)] {
        g.fill(2, y, 12, 1, GRAY);
        g.fill(knob - 1, y - 2, 3, 5, SILVER);
        g.frame(knob - 1, y - 2, 3, 5, INK);
    }
    g
}

/// A closed or open book. The open book has two pale pages and a darker spine.
fn book(open: bool) -> Glyph {
    let mut g = Glyph::new();
    if open {
        // Two pages sloping away from the spine.
        for y in 3..13 {
            let inset = (y - 3) / 2;
            g.fill(2 + inset, y, 5, 1, PAPER);
            g.fill(9 - inset, y, 5, 1, PAPER);
        }
        for y in 3..13 {
            let inset = (y - 3) / 2;
            g.set(2 + inset, y, INK);
            g.set(6 + inset, y, INK);
            g.set(9 - inset, y, INK);
            g.set(13 - inset, y, INK);
        }
        g.fill(7, 3, 2, 10, SILVER);
        g.fill(2, 13, 5, 1, INK);
        g.fill(9, 13, 5, 1, INK);
        // A couple of text lines on each page.
        g.fill(4, 6, 3, 1, GRAY);
        g.fill(4, 8, 3, 1, GRAY);
        g.fill(9, 6, 3, 1, GRAY);
        g.fill(9, 8, 3, 1, GRAY);
    } else {
        g.fill(3, 2, 9, 12, BLUE);
        g.frame(3, 2, 9, 12, INK);
        g.fill(3, 2, 2, 12, Color::rgb(0x000060));
        g.fill(6, 4, 4, 1, SILVER);
        g.fill(6, 6, 4, 1, SILVER);
        g.fill(6, 8, 3, 1, SILVER);
        g.fill(11, 2, 1, 12, Color::rgb(0x000060));
    }
    g
}

/// A page with a folded corner and a few lines of text.
fn page() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 2, 8, 12, PAPER);
    g.frame(4, 2, 8, 12, INK);
    // Folded corner.
    g.fill(9, 2, 3, 1, SILVER);
    g.fill(10, 3, 2, 1, SILVER);
    g.fill(11, 4, 1, 1, SILVER);
    g.set(9, 3, GRAY);
    g.set(10, 4, GRAY);
    // Text lines.
    for y in [5, 7, 9, 11] {
        g.fill(6, y, 4, 1, GRAY);
    }
    g
}
