//! The document model: an RGBA pixel buffer with the drawing primitives the editor's tools
//! and commands use. Everything here is original, integer-shaped drawing; the editing surface
//! only ever sees the result as an image.

use bevel::{Color, Image, Rect};

/// An RGBA bitmap. Pixels are straight-alpha sRGB, row-major from the top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<Color>,
}

impl Bitmap {
    /// A `width × height` image filled with `color`.
    pub fn new(width: i32, height: i32, color: Color) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            width,
            height,
            pixels: vec![color; (width * height) as usize],
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn rect(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        ((0..self.width).contains(&x) && (0..self.height).contains(&y))
            .then(|| (y * self.width + x) as usize)
    }

    /// The pixel at `x, y`; transparent outside the image.
    pub fn pixel(&self, x: i32, y: i32) -> Color {
        self.index(x, y)
            .map_or(Color::new(0, 0, 0, 0), |i| self.pixels[i])
    }

    /// Sets one pixel, ignoring points outside the image (GDI `SetPixel` with clipping).
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if let Some(i) = self.index(x, y) {
            self.pixels[i] = color;
        }
    }

    /// Fills `width × height` pixels at `x, y`, clipped to the image.
    pub fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        for py in y..y + height {
            for px in x..x + width {
                self.set_pixel(px, py, color);
            }
        }
    }

    /// A one-pixel Bresenham line, both ends included.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), color: Color) {
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), (to.1 - y).abs());
        let (sx, sy) = ((to.0 - x).signum(), (to.1 - y).signum());
        let mut error = dx - dy;
        loop {
            self.set_pixel(x, y, color);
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

    /// A square brush centred on `at` (VCL's `Canvas.Brush` with a square shape).
    pub fn brush(&mut self, at: (i32, i32), size: i32, color: Color) {
        let size = size.max(1);
        let offset = (size - 1) / 2;
        self.fill_rect(at.0 - offset, at.1 - offset, size, size, color);
    }

    /// A freehand stroke: overlapping square brushes along a line.
    pub fn stroke(&mut self, from: (i32, i32), to: (i32, i32), size: i32, color: Color) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        for step in 0..=steps {
            let x = from.0 + (to.0 - from.0) * step / steps;
            let y = from.1 + (to.1 - from.1) * step / steps;
            self.brush((x, y), size, color);
        }
    }

    /// A rectangle between two corners, inclusive. `fill` paints the inside; `border` paints
    /// the one-pixel outline last.
    pub fn rectangle(&mut self, a: (i32, i32), b: (i32, i32), border: Color, fill: Option<Color>) {
        let x0 = a.0.min(b.0);
        let y0 = a.1.min(b.1);
        let x1 = a.0.max(b.0);
        let y1 = a.1.max(b.1);
        if let Some(fill) = fill {
            self.fill_rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1, fill);
        }
        self.fill_rect(x0, y0, x1 - x0 + 1, 1, border);
        self.fill_rect(x0, y1, x1 - x0 + 1, 1, border);
        self.fill_rect(x0, y0, 1, y1 - y0 + 1, border);
        self.fill_rect(x1, y0, 1, y1 - y0 + 1, border);
    }

    /// The inclusive horizontal span of the ellipse at row `y`, or `None` outside it.
    fn ellipse_span(cx: f64, cy: f64, rx: f64, ry: f64, y: i32) -> Option<(i32, i32)> {
        if rx < 0.5 || ry < 0.5 {
            return None;
        }
        let dy = (f64::from(y) - cy) / ry;
        let inside = 1.0 - dy * dy;
        if inside < 0.0 {
            return None;
        }
        let span = rx * inside.sqrt();
        Some(((cx - span).round() as i32, (cx + span).round() as i32))
    }

    /// An ellipse in the rectangle between two corners. `fill` paints the inside; `border`
    /// paints a one-pixel outline.
    pub fn ellipse(&mut self, a: (i32, i32), b: (i32, i32), border: Color, fill: Option<Color>) {
        let x0 = a.0.min(b.0);
        let y0 = a.1.min(b.1);
        let x1 = a.0.max(b.0);
        let y1 = a.1.max(b.1);
        let cx = f64::from(x0 + x1) / 2.0;
        let cy = f64::from(y0 + y1) / 2.0;
        let rx = f64::from(x1 - x0) / 2.0;
        let ry = f64::from(y1 - y0) / 2.0;
        for y in y0..=y1 {
            let Some((left, right)) = Self::ellipse_span(cx, cy, rx, ry, y) else {
                continue;
            };
            if let Some(fill) = fill {
                self.fill_rect(left, y, right - left + 1, 1, fill);
            }
            let edge_row = y == y0 || y == y1;
            if edge_row && fill.is_some() {
                continue;
            }
            if edge_row {
                self.fill_rect(left, y, right - left + 1, 1, border);
            } else {
                self.set_pixel(left, y, border);
                self.set_pixel(right, y, border);
            }
        }
    }

    /// A four-connected flood fill from `at` (Win32's bucket tool). Drawing stops at every
    /// pixel whose colour differs from the seed, so a bordered region fills exactly.
    pub fn flood_fill(&mut self, at: (i32, i32), color: Color) {
        let target = self.pixel(at.0, at.1);
        if target == color || self.index(at.0, at.1).is_none() {
            return;
        }
        let mut stack = vec![at];
        while let Some((x, y)) = stack.pop() {
            if self.pixel(x, y) != target {
                continue;
            }
            // Walk to the left end of this run, then fill it and queue the rows above and
            // below.
            let mut left = x;
            while left > 0 && self.pixel(left - 1, y) == target {
                left -= 1;
            }
            let mut right = x;
            while right + 1 < self.width && self.pixel(right + 1, y) == target {
                right += 1;
            }
            for px in left..=right {
                self.set_pixel(px, y, color);
            }
            for py in [y - 1, y + 1] {
                let mut px = left;
                while px <= right {
                    if self.pixel(px, py) == target {
                        stack.push((px, py));
                        while px <= right && self.pixel(px, py) == target {
                            px += 1;
                        }
                    } else {
                        px += 1;
                    }
                }
            }
        }
    }

    /// Inverts the red, green and blue channels, keeping alpha (Image → Invert Colors).
    pub fn invert(&mut self) {
        for pixel in &mut self.pixels {
            *pixel = Color::new(255 - pixel.r, 255 - pixel.g, 255 - pixel.b, pixel.a);
        }
    }

    /// Mirrors the image left to right.
    pub fn flip_horizontal(&mut self) {
        for y in 0..self.height {
            for x in 0..self.width / 2 {
                let other = self.width - 1 - x;
                self.pixels.swap(
                    (y * self.width + x) as usize,
                    (y * self.width + other) as usize,
                );
            }
        }
    }

    /// Rotates the image a quarter turn clockwise.
    pub fn rotate_90(&mut self) {
        let mut pixels = vec![Color::default(); self.pixels.len()];
        let (width, height) = (self.width, self.height);
        for y in 0..height {
            for x in 0..width {
                let source = (y * width + x) as usize;
                let target = (x * height + (height - 1 - y)) as usize;
                pixels[target] = self.pixels[source];
            }
        }
        self.pixels = pixels;
        self.width = height;
        self.height = width;
    }

    /// Nearest-neighbour scaling (Image → Resize): each destination pixel takes the colour of
    /// the source pixel under its centre.
    pub fn resized(&self, width: i32, height: i32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let mut result = Self::new(width, height, Color::default());
        for y in 0..height {
            let sy = (y * self.height / height).min(self.height - 1);
            for x in 0..width {
                let sx = (x * self.width / width).min(self.width - 1);
                result.set_pixel(x, y, self.pixel(sx, sy));
            }
        }
        result
    }

    /// A copy of `rect` (clipped to the image); pixels outside are transparent.
    pub fn crop(&self, rect: Rect) -> Self {
        let mut result = Self::new(rect.width.max(1), rect.height.max(1), Color::default());
        for y in 0..result.height {
            for x in 0..result.width {
                result.set_pixel(x, y, self.pixel(rect.x + x, rect.y + y));
            }
        }
        result
    }

    /// Clears `rect` to `color`, clipped to the image.
    pub fn clear(&mut self, rect: Rect, color: Color) {
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                self.set_pixel(x, y, color);
            }
        }
    }

    /// Draws `source` with its top-left corner at `x, y`, source-over with straight alpha.
    pub fn blit(&mut self, source: &Bitmap, x: i32, y: i32) {
        for sy in 0..source.height {
            for sx in 0..source.width {
                let src = source.pixel(sx, sy);
                if src.a == 0 {
                    continue;
                }
                let (dx, dy) = (x + sx, y + sy);
                if src.a == 255 {
                    self.set_pixel(dx, dy, src);
                    continue;
                }
                let dst = self.pixel(dx, dy);
                let sa = u32::from(src.a);
                let da = u32::from(dst.a);
                let blend =
                    |s: u8, d: u8| ((u32::from(s) * sa + u32::from(d) * (255 - sa)) / 255) as u8;
                self.set_pixel(
                    dx,
                    dy,
                    Color::new(
                        blend(src.r, dst.r),
                        blend(src.g, dst.g),
                        blend(src.b, dst.b),
                        (sa + da * (255 - sa) / 255) as u8,
                    ),
                );
            }
        }
    }

    /// The bitmap as a bevel image, for the editing surface's `image_stretched`.
    pub fn to_image(&self) -> Image {
        let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
        for pixel in &self.pixels {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        Image::from_rgba(self.width as u32, self.height as u32, rgba)
            .expect("the document has a valid size")
    }
}

/// The bitmap the editor opens with: an original little landscape drawn from the same
/// primitives as the tools (sky, sun, two hills, a house, a tree and a path).
pub fn demo() -> Bitmap {
    let sky = Color::rgb(0x9ec2e0);
    let mut image = Bitmap::new(64, 48, sky);
    image.ellipse(
        (48, 4),
        (58, 14),
        Color::rgb(0xd0a020),
        Some(Color::rgb(0xffe060)),
    );
    image.ellipse(
        (44, 2),
        (62, 16),
        Color::rgb(0xe0b030),
        Some(Color::rgb(0xffe060)),
    );
    image.ellipse(
        (-10, 30),
        (38, 66),
        Color::rgb(0x2c6b30),
        Some(Color::rgb(0x2f7d32)),
    );
    image.ellipse(
        (20, 26),
        (78, 68),
        Color::rgb(0x24602a),
        Some(Color::rgb(0x3f9a44)),
    );
    // The house: walls, a stepped roof, a door and a window.
    image.rectangle(
        (12, 24),
        (28, 40),
        Color::rgb(0x503020),
        Some(Color::rgb(0xe8d8b0)),
    );
    for row in 0..6 {
        let inset = 6 - row;
        image.fill_rect(
            12 + inset,
            18 + row,
            17 - inset * 2,
            1,
            Color::rgb(0xa03020),
        );
    }
    image.rectangle(
        (18, 31),
        (22, 40),
        Color::rgb(0x503020),
        Some(Color::rgb(0x704020)),
    );
    image.rectangle(
        (14, 27),
        (17, 30),
        Color::rgb(0x204060),
        Some(Color::rgb(0x80c0f0)),
    );
    // The tree.
    image.rectangle(
        (41, 32),
        (43, 43),
        Color::rgb(0x503020),
        Some(Color::rgb(0x705030)),
    );
    image.ellipse(
        (36, 23),
        (48, 35),
        Color::rgb(0x1c4c1c),
        Some(Color::rgb(0x4f9a40)),
    );
    // A winding path out of the hills.
    for step in 0..10 {
        let x = 26 + step / 2;
        image.fill_rect(x, 41 - step, 3, 1, Color::rgb(0xc8b070));
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Color = Color::rgb(0xffffff);
    const BLACK: Color = Color::rgb(0x000000);
    const RED: Color = Color::rgb(0xff0000);

    #[test]
    fn line_includes_both_ends_and_stays_in_bounds() {
        let mut image = Bitmap::new(8, 8, WHITE);
        image.line((-4, 3), (20, 3), RED);
        assert_eq!(image.pixel(0, 3), RED);
        assert_eq!(image.pixel(7, 3), RED);
        assert_eq!(image.pixel(0, 2), WHITE);
        assert_eq!(image.width, 8);
    }

    #[test]
    fn flood_fill_respects_a_border_and_the_image_bounds() {
        let mut image = Bitmap::new(12, 10, WHITE);
        image.rectangle((2, 2), (8, 7), BLACK, None);
        image.flood_fill((5, 4), RED);
        assert_eq!(image.pixel(5, 4), RED);
        assert_eq!(image.pixel(2, 4), BLACK, "the border is not overwritten");
        assert_eq!(image.pixel(9, 4), WHITE, "outside the border is untouched");
        assert_eq!(image.pixel(5, 8), WHITE, "below the border is untouched");

        // A fill at the edge cannot escape the buffer.
        image.flood_fill((0, 0), RED);
        assert_eq!(image.pixel(0, 0), RED);
        assert_eq!(image.pixel(11, 9), RED);
        assert_eq!(image.pixel(5, 4), RED);
        assert_eq!(
            image.pixel(2, 4),
            BLACK,
            "the border still bounds both regions"
        );
    }

    #[test]
    fn nearest_neighbour_resize_keeps_blocks_square() {
        let mut image = Bitmap::new(2, 2, WHITE);
        image.set_pixel(0, 0, RED);
        let bigger = image.resized(4, 4);
        assert_eq!(bigger.width, 4);
        assert_eq!(bigger.pixels[0], RED);
        assert_eq!(bigger.pixels[1], RED);
        assert_eq!(bigger.pixels[4], RED);
        assert_eq!(bigger.pixels[5], RED);
        assert_eq!(bigger.pixels[2], WHITE);
        let smaller = bigger.resized(2, 2);
        assert_eq!(smaller, image);
    }

    #[test]
    fn rotate_and_flip() {
        let mut image = Bitmap::new(2, 3, WHITE);
        image.set_pixel(0, 0, RED);
        image.rotate_90();
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(
            image.pixel(2, 0),
            RED,
            "the top-left corner turns clockwise"
        );
        image.rotate_90();
        image.rotate_90();
        image.rotate_90();
        assert_eq!(image.pixel(0, 0), RED);
        image.flip_horizontal();
        assert_eq!(image.pixel(1, 0), RED);
    }

    #[test]
    fn blit_is_source_over() {
        let mut image = Bitmap::new(4, 4, WHITE);
        let mut piece = Bitmap::new(2, 2, Color::new(255, 0, 0, 128));
        piece.set_pixel(0, 0, Color::new(0, 0, 0, 0));
        image.blit(&piece, 1, 1);
        assert_eq!(image.pixel(1, 1), WHITE, "transparent pixels are skipped");
        let blended = image.pixel(2, 1);
        assert_eq!(blended.a, 255);
        assert!(blended.r > blended.g && blended.g > 0);
    }
}
