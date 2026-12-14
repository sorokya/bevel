//! Original artwork for Bevel Reports, drawn from primitives at start-up: the standard and
//! component toolbar glyphs, the preview transport glyphs, the report tree images and the
//! caption icon. No report tool's bitmap, icon or logo is copied.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`]: the toolbar's shared 16×16 list.
pub mod icon {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const PRINT: usize = 3;
    pub const PREVIEW: usize = 4;
    pub const CUT: usize = 5;
    pub const COPY: usize = 6;
    pub const PASTE: usize = 7;
    pub const UNDO: usize = 8;
    pub const REDO: usize = 9;
    pub const POINTER: usize = 10;
    pub const LABEL: usize = 11;
    pub const DBFIELD: usize = 12;
    pub const EXPRESSION: usize = 13;
    pub const SYSDATA: usize = 14;
    pub const SHAPE: usize = 15;
    pub const IMAGE: usize = 16;
    pub const RICHTEXT: usize = 17;
    pub const CHILD: usize = 18;
    pub const GROUP: usize = 19;
    pub const FIRST: usize = 20;
    pub const PRIOR: usize = 21;
    pub const NEXT: usize = 22;
    pub const LAST: usize = 23;
    pub const FIT: usize = 24;
    pub const ONE_TO_ONE: usize = 25;
    pub const WIDTH: usize = 26;
    pub const CLOSE: usize = 27;
}

/// Indices into [`tree_images`].
pub mod tree_icon {
    pub const REPORT: usize = 0;
    pub const BAND: usize = 1;

    pub const fn kind(kind: usize) -> usize {
        kind + 2
    }
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const GREY: Color = Color::rgb(0x808080);
const SILVER: Color = Color::rgb(0xc0c0c0);
const BLUE: Color = Color::rgb(0x000080);
const LIGHT_BLUE: Color = Color::rgb(0x7a9cd8);
const NAVY: Color = Color::rgb(0x283a70);
const GREEN: Color = Color::rgb(0x207020);
const RED: Color = Color::rgb(0xb02020);
const GOLD: Color = Color::rgb(0xc8a020);
const YELLOW: Color = Color::rgb(0xe8d070);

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

fn page() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(3, 1, 10, 14, WHITE);
    b.frame(3, 1, 10, 14, INK);
    b.line(9, 1, 12, 4, INK);
    b.fill(10, 1, 2, 1, SILVER);
    b.set(9, 2, SILVER);
    b.set(9, 3, SILVER);
    for y in [6, 8, 10, 12] {
        b.fill(5, y, 6, 1, SILVER);
    }
    b
}

/// The standard toolbar's New: a page with a green plus.
fn new() -> Bitmap {
    let mut b = page();
    b.fill(9, 8, 5, 5, GREEN);
    b.fill(11, 9, 1, 3, WHITE);
    b.fill(10, 10, 3, 1, WHITE);
    b
}

fn open() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 4, 13, 10, GOLD);
    b.frame(1, 4, 13, 10, INK);
    b.fill(1, 3, 6, 2, YELLOW);
    b.frame(1, 3, 6, 2, INK);
    b.fill(2, 6, 11, 7, YELLOW);
    b.fill(3, 7, 9, 1, WHITE);
    b
}

fn save() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 1, 12, 14, NAVY);
    b.frame(2, 1, 12, 14, INK);
    b.fill(4, 2, 8, 4, SILVER);
    b.fill(5, 3, 6, 2, NAVY);
    b.fill(4, 8, 8, 6, WHITE);
    b.frame(4, 8, 8, 6, INK);
    for y in [10, 12] {
        b.fill(5, y, 6, 1, SILVER);
    }
    b
}

fn print() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(4, 1, 8, 4, WHITE);
    b.frame(4, 1, 8, 4, INK);
    b.fill(2, 5, 12, 6, SILVER);
    b.frame(2, 5, 12, 6, INK);
    b.fill(3, 7, 3, 1, GREEN);
    b.fill(4, 10, 8, 5, WHITE);
    b.frame(4, 10, 8, 5, INK);
    for y in [12, 13] {
        b.fill(5, y, 6, 1, SILVER);
    }
    b
}

fn preview() -> Bitmap {
    let mut b = page();
    b.disc(10, 10, 4, CLEAR);
    b.disc(10, 10, 3, WHITE);
    for y in 7..=13 {
        for x in 7..=13 {
            if (x - 10i32).pow(2) + (y - 10i32).pow(2) >= 6
                && (x - 10i32).pow(2) + (y - 10i32).pow(2) <= 9
            {
                b.set(x, y, INK);
            }
        }
    }
    b.line(12, 12, 15, 15, INK);
    b
}

fn cut() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.line(3, 2, 9, 9, INK);
    b.line(12, 2, 6, 9, INK);
    b.disc(4, 12, 2, SILVER);
    b.disc(4, 12, 1, WHITE);
    b.disc(11, 12, 2, SILVER);
    b.disc(11, 12, 1, WHITE);
    b
}

fn copy() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(5, 1, 9, 11, WHITE);
    b.frame(5, 1, 9, 11, INK);
    b.fill(2, 4, 9, 11, WHITE);
    b.frame(2, 4, 9, 11, INK);
    for y in [7, 9, 11] {
        b.fill(4, y, 5, 1, SILVER);
    }
    b
}

fn paste() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(3, 1, 10, 14, GOLD);
    b.frame(3, 1, 10, 14, INK);
    b.fill(5, 1, 6, 3, SILVER);
    b.frame(5, 1, 6, 3, INK);
    b.fill(5, 5, 6, 8, WHITE);
    b.frame(5, 5, 6, 8, INK);
    b
}

fn undo(flip: bool) -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    for step in 0..5 {
        let x = 4 + step;
        let y = 10 - step;
        b.line(x, y, x, y + 1, BLUE);
        b.line(x, y + 1, x + 2, y + 1, BLUE);
    }
    b.line(4, 6, 6, 4, BLUE);
    b.line(4, 6, 6, 8, BLUE);
    b.line(4, 6, 4, 7, BLUE);
    b.line(9, 5, 13, 5, BLUE);
    b.line(13, 5, 13, 10, BLUE);
    b.line(13, 10, 12, 10, BLUE);
    if flip {
        let image = b.image();
        let mut out = Bitmap::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                out.set(15 - x, y, image.pixel(x as u32, y as u32));
            }
        }
        return out;
    }
    b
}

fn pointer() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    for y in 1..=11 {
        b.fill(2, y, (y + 2) / 2, 1, INK);
    }
    b.line(2, 12, 5, 9, INK);
    b.fill(5, 9, 3, 3, INK);
    b.fill(8, 12, 2, 2, INK);
    b.fill(10, 14, 3, 1, INK);
    b
}

fn label() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.line(4, 14, 8, 2, INK);
    b.line(8, 2, 12, 14, INK);
    b.line(5, 9, 11, 9, INK);
    b.fill(8, 2, 1, 1, BLUE);
    b
}

fn dbfield() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 3, 14, 10, WHITE);
    b.frame(1, 3, 14, 10, INK);
    b.fill(1, 3, 14, 3, SILVER);
    for x in [6, 11] {
        b.fill(x, 3, 1, 10, INK);
    }
    b.fill(1, 9, 14, 1, INK);
    b
}

fn expression() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.line(2, 5, 7, 5, NAVY);
    b.line(4, 3, 4, 12, NAVY);
    b.line(2, 8, 6, 8, NAVY);
    b.line(9, 6, 14, 13, NAVY);
    b.line(14, 6, 9, 13, NAVY);
    b
}

fn sysdata() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.disc(8, 8, 7, WHITE);
    b.disc(8, 8, 6, WHITE);
    for y in 1..=15 {
        for x in 1..=15 {
            let d = (x - 8i32).pow(2) + (y - 8i32).pow(2);
            if (36..=49).contains(&d) && (y <= 8 || x <= 8) {
                b.set(x, y, NAVY);
            }
        }
    }
    b.line(8, 4, 8, 8, NAVY);
    b.line(8, 8, 11, 10, NAVY);
    b
}

fn shape() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.frame(1, 2, 9, 9, BLUE);
    b.frame(2, 3, 7, 7, LIGHT_BLUE);
    b.disc(11, 11, 4, RED);
    b.disc(11, 11, 3, YELLOW);
    b
}

fn image() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 2, 14, 12, WHITE);
    b.frame(1, 2, 14, 12, INK);
    b.fill(2, 11, 12, 2, GREEN);
    b.line(3, 11, 6, 7, GREEN);
    b.line(6, 7, 9, 11, GREEN);
    b.line(8, 11, 11, 8, GREEN);
    b.line(11, 8, 13, 11, GREEN);
    b.disc(11, 5, 2, GOLD);
    b
}

fn richtext() -> Bitmap {
    let mut b = page();
    b.line(4, 5, 8, 2, INK);
    b.line(8, 2, 12, 5, INK);
    b.fill(8, 3, 1, 8, INK);
    for y in [7, 9, 11, 13] {
        b.fill(4, y, 8, 1, SILVER);
    }
    b
}

fn child() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 3, 14, 4, LIGHT_BLUE);
    b.frame(1, 3, 14, 4, INK);
    b.fill(3, 9, 12, 4, LIGHT_BLUE);
    b.frame(3, 9, 12, 4, INK);
    b.line(8, 7, 8, 9, INK);
    b.fill(7, 9, 1, 1, INK);
    b
}

fn group() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    for (y, color) in [(2, GOLD), (6, LIGHT_BLUE), (10, LIGHT_BLUE)] {
        b.fill(3, y, 8, 3, color);
        b.frame(3, y, 8, 3, INK);
    }
    b.fill(12, 2, 2, 11, NAVY);
    b.fill(12, 2, 1, 1, NAVY);
    b.fill(13, 7, 1, 1, NAVY);
    b
}

fn nav(shape: u8) -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    match shape {
        0 => {
            b.fill(3, 3, 2, 10, INK);
            b.line(6, 3, 6, 12, INK);
            b.line(6, 3, 11, 8, INK);
            b.line(11, 8, 6, 12, INK);
        }
        1 => {
            b.line(4, 3, 4, 12, INK);
            b.line(4, 3, 10, 8, INK);
            b.line(10, 8, 4, 12, INK);
        }
        2 => {
            b.line(11, 3, 11, 12, INK);
            b.line(11, 3, 5, 8, INK);
            b.line(5, 8, 11, 12, INK);
        }
        _ => {
            b.fill(11, 3, 2, 10, INK);
            b.line(9, 3, 9, 12, INK);
            b.line(9, 3, 4, 8, INK);
            b.line(4, 8, 9, 12, INK);
        }
    }
    b
}

fn fit() -> Bitmap {
    let mut b = page();
    b.line(5, 8, 7, 8, NAVY);
    b.line(8, 8, 10, 8, NAVY);
    b.line(7, 6, 7, 10, NAVY);
    b.line(9, 6, 9, 10, NAVY);
    b.fill(7, 5, 2, 1, NAVY);
    b.fill(7, 10, 2, 1, NAVY);
    b
}

fn one_to_one() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.line(2, 4, 2, 12, NAVY);
    b.line(1, 5, 2, 4, NAVY);
    b.fill(6, 7, 1, 1, NAVY);
    b.fill(8, 7, 1, 1, NAVY);
    b.line(11, 4, 11, 12, NAVY);
    b.line(10, 5, 11, 4, NAVY);
    b
}

fn width() -> Bitmap {
    let mut b = page();
    b.line(4, 8, 12, 8, NAVY);
    b.line(4, 8, 6, 6, NAVY);
    b.line(4, 8, 6, 10, NAVY);
    b.line(12, 8, 10, 6, NAVY);
    b.line(12, 8, 10, 10, NAVY);
    b
}

fn close() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.line(3, 3, 12, 12, RED);
    b.line(12, 3, 3, 12, RED);
    b
}

fn report() -> Bitmap {
    let mut b = page();
    b.fill(5, 4, 6, 2, NAVY);
    b.fill(5, 8, 6, 1, GREY);
    b.fill(5, 10, 6, 1, GREY);
    b.fill(5, 12, 4, 1, GREY);
    b
}

fn band() -> Bitmap {
    let mut b = Bitmap::new(16, 16);
    b.fill(1, 4, 5, 9, LIGHT_BLUE);
    b.frame(1, 4, 5, 9, INK);
    b.fill(7, 4, 8, 3, SILVER);
    b.fill(7, 8, 8, 5, WHITE);
    b.frame(7, 8, 8, 5, INK);
    b
}

/// The 16×16 pictures the standard toolbar, the component toolbar and the preview transport
/// use, in [`icon`] order.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        new(),
        open(),
        save(),
        print(),
        preview(),
        cut(),
        copy(),
        paste(),
        undo(false),
        undo(true),
        pointer(),
        label(),
        dbfield(),
        expression(),
        sysdata(),
        shape(),
        image(),
        richtext(),
        child(),
        group(),
        nav(0),
        nav(1),
        nav(2),
        nav(3),
        fit(),
        one_to_one(),
        width(),
        close(),
    ] {
        list.add(&glyph.image());
    }
    list
}

/// The report tree's 16×16 pictures: the report, a band, then one picture per component kind.
pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        report(),
        band(),
        label(),
        dbfield(),
        expression(),
        sysdata(),
        shape(),
        image(),
        richtext(),
        child(),
        group(),
    ] {
        list.add(&glyph.image());
    }
    list
}

/// The 16×16 caption icon: a white page with three coloured report bands.
pub fn app_icon() -> Image {
    let mut b = Bitmap::new(16, 16);
    b.fill(2, 1, 12, 14, WHITE);
    b.frame(2, 1, 12, 14, INK);
    b.fill(4, 3, 8, 2, NAVY);
    b.fill(4, 7, 8, 3, LIGHT_BLUE);
    b.fill(4, 12, 8, 1, SILVER);
    b.image()
}
