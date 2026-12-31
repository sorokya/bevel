//! Original 16×16 glyphs for the toolbar and the trees, drawn from primitives in code.
//! Nothing is copied: the shapes are plain symbols (a window, a process block, a thread,
//! a crosshair, arrows, a page) at the roles a 2002 inspector's buttons and trees had.

use bevel::{Color, Image, ImageList};

use crate::model::Kind;

/// Indices into [`images`].
pub mod icon {
    pub const WINDOWS: usize = 0;
    pub const PROCESSES: usize = 1;
    pub const THREADS: usize = 2;
    pub const FIND: usize = 3;
    pub const PROPERTIES: usize = 4;
    pub const MESSAGES: usize = 5;
    pub const CLEAR: usize = 6;
    pub const OPTIONS: usize = 7;
}

/// Indices into [`tree_images`].
pub mod tree_icon {
    pub const DESKTOP: usize = 0;
    pub const FRAME: usize = 1;
    pub const EDIT: usize = 2;
    pub const BUTTON: usize = 3;
    pub const STATIC: usize = 4;
    pub const TREE: usize = 5;
    pub const MENU: usize = 6;
    pub const SCROLLBAR: usize = 7;
    pub const COMBO: usize = 8;
    pub const DIALOG: usize = 9;
    pub const PROCESS: usize = 10;
    pub const THREAD: usize = 11;
    pub const TOOLBAR: usize = 12;
    pub const STATUS: usize = 13;
    pub const CONSOLE: usize = 14;
    pub const CLIENT: usize = 15;
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const SILVER: Color = Color::rgb(0xc0c0c0);
const GRAY: Color = Color::rgb(0x808080);
const BLUE: Color = Color::rgb(0x0000a0);
const LIGHT_BLUE: Color = Color::rgb(0x80a0e0);
const RED: Color = Color::rgb(0xc00000);
const GREEN: Color = Color::rgb(0x006020);
const PAPER: Color = Color::rgb(0xfcfcf4);

/// The tree glyph for a window kind.
pub fn kind_icon(kind: Kind) -> usize {
    match kind {
        Kind::Desktop => tree_icon::DESKTOP,
        Kind::Frame => tree_icon::FRAME,
        Kind::Client => tree_icon::CLIENT,
        Kind::Edit => tree_icon::EDIT,
        Kind::Button => tree_icon::BUTTON,
        Kind::Static => tree_icon::STATIC,
        Kind::Toolbar => tree_icon::TOOLBAR,
        Kind::Status => tree_icon::STATUS,
        Kind::Menu => tree_icon::MENU,
        Kind::Tree => tree_icon::TREE,
        Kind::ScrollBar => tree_icon::SCROLLBAR,
        Kind::Combo => tree_icon::COMBO,
        Kind::Dialog => tree_icon::DIALOG,
        Kind::Console => tree_icon::CONSOLE,
    }
}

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
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x0 += sx;
            }
            if twice <= dx {
                error += dx;
                y0 += sy;
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, radius: i32, color: Color) {
        for y in cy - radius..=cy + radius {
            for x in cx - radius..=cx + radius {
                let (dx, dy) = (x - cx, y - cy);
                if dx * dx + dy * dy <= radius * radius {
                    self.set(x, y, color);
                }
            }
        }
    }

    fn image(self) -> Image {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for pixel in self.pixels {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        Image::from_rgba(16, 16, rgba).expect("a 16×16 image")
    }
}

fn window_glyph(g: &mut Glyph, x: i32, y: i32, w: i32, h: i32, title: Color) {
    g.fill(x + 1, y + 1, w, h, WHITE);
    g.frame(x, y, w + 1, h + 1, INK);
    g.fill(x + 1, y + 1, w - 1, 4, title);
    g.line(x + w, y + 1, x + 1, y + h, GRAY);
}

fn toolbar_glyph() -> Image {
    let mut g = Glyph::new();
    window_glyph(&mut g, 1, 2, 14, 12, BLUE);
    g.fill(3, 8, 2, 2, INK);
    g.fill(6, 8, 2, 2, INK);
    g.fill(9, 8, 2, 2, INK);
    g.fill(3, 11, 8, 1, SILVER);
    g.image()
}

fn process_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(2, 2, 12, 9, PAPER);
    g.frame(1, 1, 13, 10, INK);
    g.fill(2, 2, 12, 2, BLUE);
    g.fill(3, 5, 3, 2, GREEN);
    g.fill(7, 5, 3, 2, GRAY);
    g.fill(3, 8, 7, 1, SILVER);
    g.fill(6, 12, 4, 2, INK);
    g.image()
}

fn thread_glyph() -> Image {
    let mut g = Glyph::new();
    g.line(2, 3, 13, 3, BLUE);
    g.line(2, 8, 13, 8, GREEN);
    g.line(2, 13, 13, 13, RED);
    for (x, y, color) in [(2, 3, BLUE), (2, 8, GREEN), (2, 13, RED)] {
        g.fill(x, y - 1, 2, 3, color);
    }
    g.image()
}

fn find_glyph() -> Image {
    let mut g = Glyph::new();
    g.disc(7, 7, 4, WHITE);
    for angle in 0..32 {
        let a = f64::from(angle) * std::f64::consts::TAU / 32.0;
        let x = 7 + (a.cos() * 4.0).round() as i32;
        let y = 7 + (a.sin() * 4.0).round() as i32;
        g.set(x, y, INK);
    }
    g.line(7, 2, 7, 12, INK);
    g.line(2, 7, 12, 7, INK);
    g.line(11, 11, 14, 14, RED);
    g.image()
}

fn properties_glyph() -> Image {
    let mut g = Glyph::new();
    window_glyph(&mut g, 1, 2, 14, 12, BLUE);
    g.fill(4, 4, 5, 2, PAPER);
    g.fill(4, 8, 2, 1, INK);
    g.fill(7, 8, 2, 1, INK);
    g.fill(10, 8, 2, 1, INK);
    g.fill(4, 11, 8, 1, SILVER);
    g.image()
}

fn messages_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(2, 3, 12, 10, WHITE);
    g.frame(1, 2, 13, 11, INK);
    g.line(1, 2, 7, 8, GRAY);
    g.line(13, 2, 7, 8, GRAY);
    g.line(2, 12, 6, 8, SILVER);
    g.line(12, 12, 8, 8, SILVER);
    g.image()
}

fn clear_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(3, 4, 10, 9, PAPER);
    g.frame(2, 3, 11, 10, INK);
    g.line(4, 5, 10, 12, RED);
    g.line(10, 5, 4, 12, RED);
    g.image()
}

fn options_glyph() -> Image {
    let mut g = Glyph::new();
    g.disc(7, 7, 5, SILVER);
    g.disc(7, 7, 3, WHITE);
    g.disc(7, 7, 1, GRAY);
    for y in 2..13 {
        if y % 2 == 0 {
            g.set(7, y, GRAY);
            g.set(10, y, GRAY);
        }
    }
    g.image()
}

fn desktop_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 3, 14, 10, BLUE);
    g.frame(1, 3, 14, 10, INK);
    g.fill(3, 5, 5, 3, LIGHT_BLUE);
    g.fill(9, 5, 4, 3, WHITE);
    g.fill(3, 9, 4, 2, WHITE);
    g.fill(8, 9, 3, 2, LIGHT_BLUE);
    g.fill(6, 13, 4, 1, INK);
    g.image()
}

fn frame_glyph() -> Image {
    let mut g = Glyph::new();
    window_glyph(&mut g, 1, 2, 14, 12, BLUE);
    g.fill(3, 7, 10, 6, PAPER);
    g.image()
}

fn edit_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 3, 14, 10, WHITE);
    g.frame(0, 2, 16, 12, INK);
    g.fill(3, 5, 9, 1, GRAY);
    g.fill(3, 8, 7, 1, SILVER);
    g.fill(3, 11, 5, 1, SILVER);
    g.image()
}

fn button_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(2, 5, 12, 7, SILVER);
    g.frame(1, 4, 14, 9, INK);
    g.fill(2, 5, 12, 1, WHITE);
    g.fill(4, 8, 8, 1, GRAY);
    g.image()
}

fn static_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(3, 6, 2, 1, INK);
    g.fill(6, 6, 1, 1, INK);
    g.fill(8, 6, 2, 1, INK);
    g.fill(11, 6, 2, 1, INK);
    g.fill(3, 9, 9, 1, SILVER);
    g.image()
}

fn tree_glyph() -> Image {
    let mut g = Glyph::new();
    g.line(4, 3, 4, 12, GRAY);
    g.line(4, 6, 7, 6, GRAY);
    g.line(4, 10, 7, 10, GRAY);
    g.fill(2, 2, 4, 3, BLUE);
    g.fill(8, 4, 6, 4, PAPER);
    g.frame(7, 3, 8, 6, INK);
    g.fill(8, 8, 6, 4, PAPER);
    g.frame(7, 7, 8, 6, INK);
    g.image()
}

fn menu_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 4, 14, 10, SILVER);
    g.frame(0, 3, 16, 12, INK);
    g.fill(2, 5, 12, 1, WHITE);
    g.fill(2, 7, 10, 1, GRAY);
    g.fill(2, 9, 8, 1, GRAY);
    g.fill(2, 11, 11, 1, GRAY);
    g.image()
}

fn scrollbar_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(3, 2, 10, 2, SILVER);
    g.frame(2, 1, 12, 4, INK);
    g.fill(3, 6, 10, 2, SILVER);
    g.frame(2, 5, 12, 4, INK);
    g.fill(3, 10, 10, 2, SILVER);
    g.frame(2, 9, 12, 4, INK);
    g.image()
}

fn combo_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 3, 10, 7, WHITE);
    g.frame(0, 2, 11, 8, INK);
    g.fill(11, 2, 5, 8, SILVER);
    g.frame(10, 2, 6, 8, INK);
    g.line(12, 5, 13, 6, INK);
    g.line(14, 5, 13, 6, INK);
    g.fill(12, 11, 2, 1, INK);
    g.image()
}

fn dialog_glyph() -> Image {
    let mut g = Glyph::new();
    window_glyph(&mut g, 2, 1, 12, 13, GREEN);
    g.fill(4, 8, 8, 1, GRAY);
    g.fill(4, 10, 5, 1, SILVER);
    g.image()
}

fn console_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, Color::rgb(0x101820));
    g.frame(0, 1, 16, 14, INK);
    g.fill(3, 5, 4, 1, Color::rgb(0x80ff80));
    g.fill(8, 5, 4, 1, Color::rgb(0x80ff80));
    g.fill(3, 8, 7, 1, SILVER);
    g.fill(3, 11, 8, 1, SILVER);
    g.image()
}

fn status_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 5, 14, 7, SILVER);
    g.frame(0, 4, 16, 9, INK);
    g.fill(2, 6, 5, 4, PAPER);
    g.fill(8, 7, 6, 1, GRAY);
    g.fill(8, 9, 4, 1, GRAY);
    g.image()
}

fn client_glyph() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 3, 14, 10, Color::rgb(0xd8d8d8));
    g.frame(0, 2, 16, 12, INK);
    g.fill(3, 5, 2, 2, INK);
    g.fill(11, 5, 2, 2, INK);
    g.fill(3, 9, 2, 2, INK);
    g.fill(11, 9, 2, 2, INK);
    g.image()
}

/// The toolbar's image list.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        toolbar_glyph(),
        process_glyph(),
        thread_glyph(),
        find_glyph(),
        properties_glyph(),
        messages_glyph(),
        clear_glyph(),
        options_glyph(),
    ] {
        list.add(&glyph);
    }
    list
}

/// The trees' image list, indexed by [`kind_icon`] and the process/thread constants.
pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in [
        desktop_glyph(),
        frame_glyph(),
        edit_glyph(),
        button_glyph(),
        static_glyph(),
        tree_glyph(),
        menu_glyph(),
        scrollbar_glyph(),
        combo_glyph(),
        dialog_glyph(),
        process_glyph(),
        thread_glyph(),
        toolbar_glyph(),
        status_glyph(),
        console_glyph(),
        client_glyph(),
    ] {
        list.add(&glyph);
    }
    list
}
