//! Original 16×16 glyphs for the toolbar and format bar, drawn from primitives. The shapes
//! are plain 2002-era symbols (pages, a folder, a disk, a printer, scissors, alignment bars);
//! no product bitmap is copied.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const PRINT: usize = 3;
    pub const PREVIEW: usize = 4;
    pub const FIND: usize = 5;
    pub const CUT: usize = 6;
    pub const COPY: usize = 7;
    pub const PASTE: usize = 8;
    pub const UNDO: usize = 9;
    pub const DATE: usize = 10;
    pub const BOLD: usize = 11;
    pub const ITALIC: usize = 12;
    pub const UNDERLINE: usize = 13;
    pub const COLOR: usize = 14;
    pub const ALIGN_LEFT: usize = 15;
    pub const ALIGN_CENTER: usize = 16;
    pub const ALIGN_RIGHT: usize = 17;
    pub const BULLETS: usize = 18;
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const PAPER: Color = Color::rgb(0xfcfcf4);
const GRAY: Color = Color::rgb(0x808080);
const SILVER: Color = Color::rgb(0xc0c0c0);
const YELLOW: Color = Color::rgb(0xf0c040);
const SHADE: Color = Color::rgb(0xd8b030);
const BLUE: Color = Color::rgb(0x204080);
const RED: Color = Color::rgb(0xc00000);
const GREEN: Color = Color::rgb(0x206020);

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

    /// Draws a 5×7 letter at `x, y`, scaled two pixels per dot.
    fn letter(&mut self, x: i32, y: i32, pattern: [&str; 7], color: Color) {
        for (row, line) in pattern.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                if ch == '#' {
                    self.fill(x + col as i32 * 2, y + row as i32 * 2, 2, 2, color);
                }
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

const LETTER_B: [&str; 7] = [
    "####.", "#...#", "#...#", "####.", "#...#", "#...#", "####.",
];
const LETTER_U: [&str; 7] = [
    "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
];
const LETTER_A: [&str; 7] = [
    ".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
];

fn page() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 1, 10, 14, WHITE);
    g.frame(3, 1, 10, 14, INK);
    g.line(10, 1, 12, 3, INK);
    g.fill(4, 4, 6, 1, GRAY);
    g.fill(4, 6, 8, 1, SILVER);
    g.fill(4, 8, 8, 1, SILVER);
    g.fill(4, 10, 6, 1, SILVER);
    g
}

fn new() -> Glyph {
    page()
}

fn open() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 5, 12, 9, YELLOW);
    g.frame(2, 5, 12, 9, INK);
    g.fill(3, 3, 5, 2, YELLOW);
    g.frame(3, 2, 6, 3, INK);
    g.line(2, 7, 13, 7, SHADE);
    g.fill(4, 9, 8, 1, WHITE);
    g
}

fn save() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 1, 12, 14, BLUE);
    g.frame(2, 1, 12, 14, INK);
    g.fill(4, 2, 7, 4, SILVER);
    g.frame(4, 2, 7, 4, INK);
    g.fill(10, 2, 2, 4, GRAY);
    g.fill(5, 9, 7, 5, WHITE);
    g.frame(5, 9, 7, 5, INK);
    g.fill(6, 11, 5, 1, SILVER);
    g
}

fn print() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 1, 8, 6, WHITE);
    g.frame(4, 1, 8, 6, INK);
    g.fill(3, 4, 10, 1, GRAY);
    g.fill(2, 6, 12, 6, SILVER);
    g.frame(2, 6, 12, 6, INK);
    g.fill(4, 7, 4, 1, GREEN);
    g.fill(5, 10, 6, 5, WHITE);
    g.frame(5, 10, 6, 5, INK);
    g.fill(6, 12, 4, 1, SILVER);
    g
}

fn preview() -> Glyph {
    let mut g = page();
    g.fill(7, 6, 4, 4, WHITE);
    g.frame(7, 6, 4, 4, BLUE);
    g.line(7, 9, 2, 14, BLUE);
    g.line(8, 10, 3, 14, BLUE);
    g
}

fn find() -> Glyph {
    let mut g = Glyph::new();
    // Two lens rings joined by a bridge, with the barrel below: an original binoculars.
    for (left, top) in [(1, 3), (9, 3)] {
        g.fill(left, top, 6, 7, SILVER);
        g.frame(left, top, 6, 7, INK);
        g.fill(left + 1, top + 1, 4, 5, WHITE);
        g.fill(left + 1, top + 4, 4, 2, BLUE);
        g.frame(left + 1, top + 1, 4, 5, GRAY);
    }
    g.fill(6, 5, 4, 3, INK);
    g.fill(7, 4, 2, 1, INK);
    g.fill(3, 10, 2, 4, INK);
    g.fill(11, 10, 2, 4, INK);
    g.fill(3, 13, 3, 1, INK);
    g.fill(10, 13, 3, 1, INK);
    g
}

fn cut() -> Glyph {
    let mut g = Glyph::new();
    g.line(3, 2, 11, 11, INK);
    g.line(4, 2, 12, 11, INK);
    g.line(12, 2, 4, 11, INK);
    g.line(11, 2, 3, 11, INK);
    g.frame(1, 10, 3, 3, INK);
    g.frame(12, 10, 3, 3, INK);
    g
}

fn copy() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 2, 8, 11, WHITE);
    g.frame(4, 2, 8, 11, INK);
    g.fill(2, 4, 8, 11, PAPER);
    g.frame(2, 4, 8, 11, INK);
    g.fill(3, 6, 6, 1, SILVER);
    g.fill(3, 8, 6, 1, SILVER);
    g
}

fn paste() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 3, 8, 12, PAPER);
    g.frame(4, 3, 8, 12, INK);
    g.fill(6, 1, 4, 3, SILVER);
    g.frame(6, 1, 4, 3, INK);
    g.fill(6, 6, 4, 1, SILVER);
    g.fill(6, 8, 5, 1, SILVER);
    g
}

fn undo() -> Glyph {
    let mut g = Glyph::new();
    g.line(3, 10, 9, 10, INK);
    g.line(9, 10, 12, 8, INK);
    g.line(3, 10, 3, 7, INK);
    g.line(3, 7, 5, 5, INK);
    g.line(3, 7, 5, 9, INK);
    g.line(5, 5, 8, 5, INK);
    g.line(8, 5, 11, 7, INK);
    g
}

fn date() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 3, 10, 10, WHITE);
    g.frame(2, 3, 10, 10, INK);
    g.fill(2, 3, 10, 3, RED);
    g.frame(2, 3, 10, 3, INK);
    g.fill(4, 1, 1, 3, INK);
    g.fill(9, 1, 1, 3, INK);
    g.fill(4, 8, 2, 2, GRAY);
    g.fill(7, 8, 2, 2, GRAY);
    g.fill(4, 11, 2, 1, SILVER);
    g.fill(7, 11, 2, 1, SILVER);
    g.line(10, 9, 14, 12, BLUE);
    g.line(10, 10, 13, 13, BLUE);
    g.frame(10, 11, 5, 4, BLUE);
    g
}

fn bold() -> Glyph {
    let mut g = Glyph::new();
    g.letter(3, 1, LETTER_B, INK);
    g
}

fn italic() -> Glyph {
    let mut g = Glyph::new();
    for row in 0..7 {
        let shift = (6 - row) / 3;
        g.fill(5 + shift, 1 + row * 2, 4, 2, INK);
    }
    g.line(4, 1, 7, 1, INK);
    g
}

fn underline() -> Glyph {
    let mut g = Glyph::new();
    g.letter(3, 0, LETTER_U, INK);
    g.fill(2, 14, 12, 2, INK);
    g
}

fn color() -> Glyph {
    let mut g = Glyph::new();
    g.letter(3, 0, LETTER_A, INK);
    g.fill(2, 14, 12, 2, RED);
    g
}

fn align(left: bool, center: bool) -> Glyph {
    let mut g = Glyph::new();
    for (row, width) in [(2, 12), (5, 8), (8, 12), (11, 6)] {
        let x = if left {
            2
        } else if center {
            2 + (12 - width) / 2
        } else {
            2 + 12 - width
        };
        g.fill(x, row, width, 1, INK);
    }
    g
}

fn bullets() -> Glyph {
    let mut g = Glyph::new();
    for row in [2, 7, 12] {
        g.fill(2, row, 2, 2, INK);
        g.fill(6, row, 8, 1, INK);
    }
    g
}

/// All toolbar and format-bar images, in [`icon`] order.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        new(),
        open(),
        save(),
        print(),
        preview(),
        find(),
        cut(),
        copy(),
        paste(),
        undo(),
        date(),
        bold(),
        italic(),
        underline(),
        color(),
        align(true, false),
        align(false, true),
        align(false, false),
        bullets(),
    ] {
        list.add(&glyph.image());
    }
    list
}
