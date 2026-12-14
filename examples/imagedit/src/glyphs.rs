//! Original 16×16 glyphs for the standard toolbar and the tool palette, drawn from
//! primitives in code. No product artwork is copied: these are plain symbols (a pencil, a
//! brush, a bucket, a floppy) at the roles a 2002 image editor's buttons had.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const SELECT: usize = 0;
    pub const PENCIL: usize = 1;
    pub const BRUSH: usize = 2;
    pub const ERASER: usize = 3;
    pub const FILL: usize = 4;
    pub const PICKER: usize = 5;
    pub const LINE: usize = 6;
    pub const RECT: usize = 7;
    pub const RECT_FILLED: usize = 8;
    pub const ELLIPSE: usize = 9;
    pub const ELLIPSE_FILLED: usize = 10;
    pub const TEXT: usize = 11;
    pub const NEW: usize = 12;
    pub const OPEN: usize = 13;
    pub const SAVE: usize = 14;
    pub const UNDO: usize = 15;
    pub const REDO: usize = 16;
    pub const CUT: usize = 17;
    pub const COPY: usize = 18;
    pub const PASTE: usize = 19;
    pub const ZOOM_IN: usize = 20;
    pub const ZOOM_OUT: usize = 21;
    pub const GRID: usize = 22;
    pub const COUNT: usize = 23;
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const SILVER: Color = Color::rgb(0xc0c0c0);
const GREY: Color = Color::rgb(0x808080);
const BLUE: Color = Color::rgb(0x0000a0);
const LIGHT_BLUE: Color = Color::rgb(0x80a0e0);
const RED: Color = Color::rgb(0xff0000);
const GREEN: Color = Color::rgb(0x008000);
const YELLOW: Color = Color::rgb(0xffff00);
const BROWN: Color = Color::rgb(0x805020);
const PINK: Color = Color::rgb(0xf0a0a0);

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

    fn line(&mut self, from: (i32, i32), to: (i32, i32), color: Color) {
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), (to.1 - y).abs());
        let (sx, sy) = ((to.0 - x).signum(), (to.1 - y).signum());
        let mut error = dx - dy;
        loop {
            self.set(x, y, color);
            if (x, y) == to {
                break;
            }
            let twice = 2 * error;
            if twice > -dy {
                error -= dy;
                x += sx;
            }
            if twice < dx {
                error += dx;
                y += sy;
            }
        }
    }

    /// A dashed one-pixel frame, as a selection rectangle is drawn.
    fn dashed_frame(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        for px in (x..x + width).step_by(2) {
            self.set(px, y, color);
            self.set(px, y + height - 1, color);
        }
        for py in (y..y + height).step_by(2) {
            self.set(x, py, color);
            self.set(x + width - 1, py, color);
        }
    }

    fn ellipse(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color, fill: bool) {
        let cx = f64::from(x + width - 1) / 2.0;
        let cy = f64::from(y + height - 1) / 2.0;
        let rx = f64::from(width - 1) / 2.0;
        let ry = f64::from(height - 1) / 2.0;
        for py in y..y + height {
            let dy = (f64::from(py) - cy) / ry.max(0.5);
            let inside = 1.0 - dy * dy;
            if inside < 0.0 {
                continue;
            }
            let span = rx * inside.sqrt();
            let left = (cx - span).round() as i32;
            let right = (cx + span).round() as i32;
            if fill {
                self.fill(left, py, right - left + 1, 1, color);
            } else {
                self.set(left, py, color);
                self.set(right, py, color);
            }
        }
    }

    fn triangle_left(&mut self, x: i32, y: i32, height: i32, color: Color) {
        let half = height / 2;
        for row in 0..height {
            let inset = (row - half).abs();
            let width = half - inset + 1;
            self.fill(x + inset, y + row, width, 1, color);
        }
    }

    fn triangle_right(&mut self, x: i32, y: i32, height: i32, color: Color) {
        let half = height / 2;
        for row in 0..height {
            let width = half - (row - half).abs() + 1;
            self.fill(x, y + row, width, 1, color);
        }
    }

    fn image(&self) -> Image {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for pixel in &self.pixels {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        Image::from_rgba(16, 16, rgba).expect("16×16 RGBA is a valid image")
    }
}

/// The image list the toolbar and the tool palette share.
/// The editor's 16×16 caption icon: a framed picture with a pencil, original art.
pub fn app_icon() -> Image {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 11, WHITE);
    g.fill(2, 3, 12, 9, LIGHT_BLUE);
    g.fill(2, 7, 12, 5, GREEN);
    g.fill(4, 5, 2, 2, YELLOW);
    g.line((2, 11), (6, 7), INK);
    g.line((6, 7), (12, 11), INK);
    g.frame(1, 2, 14, 11, INK);
    g.fill(11, 6, 2, 7, BROWN);
    g.set(11, 6, YELLOW);
    g.frame(11, 6, 2, 7, INK);
    g.image()
}

pub fn images() -> ImageList {
    let builders: [fn() -> Glyph; icon::COUNT] = [
        glyph_select,
        glyph_pencil,
        glyph_brush,
        glyph_eraser,
        glyph_fill,
        glyph_picker,
        glyph_line,
        glyph_rect,
        glyph_rect_filled,
        glyph_ellipse,
        glyph_ellipse_filled,
        glyph_text,
        glyph_new,
        glyph_open,
        glyph_save,
        glyph_undo,
        glyph_redo,
        glyph_cut,
        glyph_copy,
        glyph_paste,
        glyph_zoom_in,
        glyph_zoom_out,
        glyph_grid,
    ];
    let mut list = ImageList::new(16, 16);
    for build in builders {
        list.add(&build().image());
    }
    list
}

fn glyph_select() -> Glyph {
    let mut g = Glyph::new();
    g.dashed_frame(2, 3, 12, 10, INK);
    g.set(2, 3, WHITE);
    g.set(13, 12, WHITE);
    g
}

fn glyph_pencil() -> Glyph {
    let mut g = Glyph::new();
    for i in 0..6 {
        g.fill(5 + i, 10 - i, 2, 2, YELLOW);
    }
    g.fill(10, 3, 2, 2, PINK);
    g.fill(3, 12, 2, 2, INK);
    g.line((6, 9), (11, 4), BROWN);
    g
}

fn glyph_brush() -> Glyph {
    let mut g = Glyph::new();
    for i in 0..4 {
        g.fill(9 + i, 8 - i, 2, 2, BROWN);
    }
    g.fill(10, 3, 3, 3, SILVER);
    g.frame(10, 3, 3, 3, INK);
    g.fill(4, 10, 5, 3, INK);
    g.fill(3, 12, 4, 2, INK);
    g.set(3, 13, GREY);
    g
}

fn glyph_eraser() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 8, 8, 4, PINK);
    g.fill(6, 5, 7, 4, PINK);
    g.frame(3, 8, 8, 4, INK);
    g.frame(6, 5, 7, 4, INK);
    g.fill(2, 11, 8, 1, WHITE);
    g
}

fn glyph_fill() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 7, 7, 6, SILVER);
    g.frame(3, 7, 7, 6, INK);
    g.line((5, 5), (7, 7), INK);
    g.line((10, 4), (12, 6), INK);
    g.fill(12, 3, 2, 3, BLUE);
    g.fill(12, 6, 2, 2, LIGHT_BLUE);
    g.fill(11, 2, 2, 2, GREY);
    g
}

fn glyph_picker() -> Glyph {
    let mut g = Glyph::new();
    g.line((4, 12), (10, 6), BROWN);
    g.line((5, 12), (11, 6), BROWN);
    g.fill(9, 2, 4, 4, RED);
    g.frame(9, 2, 4, 4, INK);
    g.set(8, 3, INK);
    g.set(3, 13, INK);
    g
}

fn glyph_line() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 12), (12, 3), INK);
    g.line((4, 12), (12, 4), GREY);
    g
}

fn glyph_rect() -> Glyph {
    let mut g = Glyph::new();
    g.frame(3, 4, 10, 8, INK);
    g
}

fn glyph_rect_filled() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 4, 10, 8, LIGHT_BLUE);
    g.frame(3, 4, 10, 8, INK);
    g
}

fn glyph_ellipse() -> Glyph {
    let mut g = Glyph::new();
    g.ellipse(3, 4, 10, 8, INK, false);
    g
}

fn glyph_ellipse_filled() -> Glyph {
    let mut g = Glyph::new();
    g.ellipse(3, 4, 10, 8, LIGHT_BLUE, true);
    g.ellipse(3, 4, 10, 8, INK, false);
    g
}

fn glyph_text() -> Glyph {
    let mut g = Glyph::new();
    g.line((5, 12), (8, 3), INK);
    g.line((8, 3), (11, 12), INK);
    g.line((6, 9), (10, 9), INK);
    g
}

fn glyph_new() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 2, 8, 11, WHITE);
    g.frame(4, 2, 8, 11, INK);
    g.fill(4, 2, 3, 3, WHITE);
    g.line((9, 2), (11, 4), INK);
    g.fill(9, 2, 2, 1, WHITE);
    g
}

fn glyph_open() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 5, 12, 8, YELLOW);
    g.frame(2, 5, 12, 8, INK);
    g.fill(3, 3, 6, 3, YELLOW);
    g.frame(3, 3, 6, 3, INK);
    g.fill(4, 7, 8, 1, WHITE);
    g
}

fn glyph_save() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 2, 10, 11, BLUE);
    g.frame(3, 2, 10, 11, INK);
    g.fill(6, 2, 4, 3, SILVER);
    g.fill(5, 7, 6, 5, WHITE);
    g.frame(5, 7, 6, 5, INK);
    g
}

fn glyph_undo() -> Glyph {
    let mut g = Glyph::new();
    g.fill(5, 6, 7, 2, GREEN);
    g.fill(10, 8, 2, 3, GREEN);
    g.triangle_left(3, 4, 7, GREEN);
    g
}

fn glyph_redo() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 6, 7, 2, GREEN);
    g.fill(3, 8, 2, 3, GREEN);
    g.triangle_right(9, 4, 7, GREEN);
    g
}

fn glyph_cut() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 3), (11, 11), GREY);
    g.line((11, 3), (3, 11), GREY);
    g.fill(2, 12, 2, 2, INK);
    g.fill(11, 12, 2, 2, INK);
    g
}

fn glyph_copy() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 2, 8, 9, WHITE);
    g.frame(2, 2, 8, 9, INK);
    g.fill(5, 5, 8, 9, WHITE);
    g.frame(5, 5, 8, 9, INK);
    g
}

fn glyph_paste() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 3, 10, 11, SILVER);
    g.frame(3, 3, 10, 11, INK);
    g.fill(6, 2, 4, 3, GREY);
    g.frame(6, 2, 4, 3, INK);
    g.fill(5, 6, 6, 1, WHITE);
    g.fill(5, 8, 6, 1, WHITE);
    g.fill(5, 10, 6, 1, WHITE);
    g
}

fn glyph_zoom_in() -> Glyph {
    let mut g = Glyph::new();
    g.ellipse(2, 2, 9, 9, INK, false);
    g.line((10, 10), (13, 13), INK);
    g.line((11, 10), (13, 12), GREY);
    g.fill(5, 6, 4, 1, INK);
    g.fill(6, 5, 2, 3, INK);
    g
}

fn glyph_zoom_out() -> Glyph {
    let mut g = Glyph::new();
    g.ellipse(2, 2, 9, 9, INK, false);
    g.line((10, 10), (13, 13), INK);
    g.line((11, 10), (13, 12), GREY);
    g.fill(5, 6, 4, 1, INK);
    g
}

fn glyph_grid() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 3, 12, 10, INK);
    g.fill(6, 3, 1, 10, GREY);
    g.fill(10, 3, 1, 10, GREY);
    g.fill(2, 6, 12, 1, GREY);
    g.fill(2, 10, 12, 1, GREY);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_has_opaque_pixels_and_a_transparent_corner() {
        let list_builders: [fn() -> Glyph; icon::COUNT] = [
            glyph_select,
            glyph_pencil,
            glyph_brush,
            glyph_eraser,
            glyph_fill,
            glyph_picker,
            glyph_line,
            glyph_rect,
            glyph_rect_filled,
            glyph_ellipse,
            glyph_ellipse_filled,
            glyph_text,
            glyph_new,
            glyph_open,
            glyph_save,
            glyph_undo,
            glyph_redo,
            glyph_cut,
            glyph_copy,
            glyph_paste,
            glyph_zoom_in,
            glyph_zoom_out,
            glyph_grid,
        ];
        for (index, build) in list_builders.into_iter().enumerate() {
            let image = build().image();
            let rgba = image.rgba();
            let opaque = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] != 0).count();
            assert!(opaque > 8, "glyph {index} is drawn");
            assert_eq!(rgba[3], 0, "glyph {index} has a transparent corner");
        }
    }

    #[test]
    fn the_image_list_has_every_icon() {
        let list = images();
        assert_eq!(list.len(), icon::COUNT);
    }
}
