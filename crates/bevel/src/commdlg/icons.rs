//! bevel's own common-dialog glyphs: folders, pages, drives and the places bar.
//!
//! Everything here is drawn from rectangles, triangles and discs in the 16-colour palette,
//! like the message-box icons: no Microsoft bitmaps are copied. The same 16×16 pictures are
//! scaled by two for the 32×32 places bar.

use std::sync::OnceLock;

use crate::image::{Image, ImageList};

type Rgba = [u8; 4];
const CLEAR: Rgba = [0, 0, 0, 0];
const WHITE: Rgba = [255, 255, 255, 255];
const GRAY: Rgba = [128, 128, 128, 255];
const DARK: Rgba = [64, 64, 64, 255];
const YELLOW: Rgba = [255, 214, 90, 255];
const YELLOW_DARK: Rgba = [196, 150, 32, 255];
const BLUE: Rgba = [0, 84, 227, 255];
const SKY: Rgba = [120, 190, 255, 255];
const GREEN: Rgba = [70, 150, 70, 255];

const SIZE: i32 = 16;

#[derive(Clone, Copy)]
struct Canvas([Rgba; (SIZE * SIZE) as usize]);

impl Canvas {
    fn new() -> Self {
        Self([CLEAR; (SIZE * SIZE) as usize])
    }

    fn set(&mut self, x: i32, y: i32, color: Rgba) {
        if (0..SIZE).contains(&x) && (0..SIZE).contains(&y) {
            self.0[(y * SIZE + x) as usize] = color;
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: Rgba) {
        for y in y..y + height {
            for x in x..x + width {
                self.set(x, y, color);
            }
        }
    }

    fn frame(&mut self, x: i32, y: i32, width: i32, height: i32, color: Rgba) {
        for x in x..x + width {
            self.set(x, y, color);
            self.set(x, y + height - 1, color);
        }
        for y in y..y + height {
            self.set(x, y, color);
            self.set(x + width - 1, y, color);
        }
    }

    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Rgba) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            self.set(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let doubled = 2 * error;
            if doubled >= dy {
                error += dy;
                x0 += sx;
            }
            if doubled <= dx {
                error += dx;
                y0 += sy;
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, radius: i32, color: Rgba) {
        for y in -radius..=radius {
            for x in -radius..=radius {
                if x * x + y * y <= radius * radius {
                    self.set(cx + x, cy + y, color);
                }
            }
        }
    }

    fn image(self) -> Image {
        let rgba = self.0.iter().flatten().copied().collect();
        Image::from_rgba(SIZE as u32, SIZE as u32, rgba).expect("16×16 pixels")
    }

    fn scaled(self) -> Image {
        let mut rgba = Vec::with_capacity((64 * 64 * 4) as usize);
        for y in 0..SIZE * 2 {
            for x in 0..SIZE * 2 {
                rgba.extend_from_slice(&self.0[((y / 2) * SIZE + x / 2) as usize]);
            }
        }
        Image::from_rgba((SIZE * 2) as u32, (SIZE * 2) as u32, rgba).expect("32×32 pixels")
    }
}

/// A closed yellow folder with a darker outline.
fn folder_canvas() -> Canvas {
    let mut c = Canvas::new();
    c.rect(1, 3, 6, 3, YELLOW);
    c.rect(1, 4, 14, 9, YELLOW);
    c.frame(1, 4, 14, 9, YELLOW_DARK);
    c.line(1, 4, 6, 4, WHITE);
    c.rect(2, 6, 12, 1, WHITE);
    c.rect(2, 12, 12, 1, YELLOW_DARK);
    c
}

/// A white page with a folded corner and blue text lines.
fn page_canvas(image: bool) -> Canvas {
    let mut c = Canvas::new();
    c.rect(3, 1, 9, 14, WHITE);
    c.frame(3, 1, 9, 14, DARK);
    c.rect(10, 1, 2, 2, GRAY);
    c.line(11, 2, 11, 3, DARK);
    c.line(10, 3, 11, 2, DARK);
    if image {
        c.rect(5, 5, 5, 5, SKY);
        c.rect(5, 8, 5, 2, GREEN);
        c.rect(8, 5, 2, 2, YELLOW);
    } else {
        for y in [5, 7, 9, 11] {
            c.rect(5, y, 5, 1, BLUE);
        }
    }
    c
}

/// A program: a window with a blue title bar.
fn program_canvas() -> Canvas {
    let mut c = Canvas::new();
    c.rect(1, 2, 14, 12, WHITE);
    c.frame(1, 2, 14, 12, DARK);
    c.rect(2, 3, 12, 3, BLUE);
    c.rect(2, 6, 12, 7, WHITE);
    c.rect(3, 7, 4, 1, GRAY);
    c.rect(3, 9, 6, 1, GRAY);
    c
}

/// A hard disk with a slot and a light.
fn drive_canvas() -> Canvas {
    let mut c = Canvas::new();
    c.rect(1, 4, 14, 8, GRAY);
    c.frame(1, 4, 14, 8, DARK);
    c.rect(2, 5, 12, 2, [230, 230, 230, 255]);
    c.rect(10, 9, 2, 1, GREEN);
    c
}

/// A monitor on a stand, or two connected for the network place.
fn computer_canvas(network: bool) -> Canvas {
    let mut c = Canvas::new();
    if network {
        c.rect(0, 4, 9, 7, WHITE);
        c.frame(0, 4, 9, 7, DARK);
        c.rect(1, 5, 7, 5, SKY);
        c.rect(10, 6, 6, 5, WHITE);
        c.frame(10, 6, 6, 5, DARK);
        c.rect(11, 7, 4, 3, SKY);
        c.rect(7, 7, 3, 1, DARK);
    } else {
        c.rect(1, 1, 12, 9, WHITE);
        c.frame(1, 1, 12, 9, DARK);
        c.rect(2, 2, 10, 7, SKY);
        c.rect(5, 10, 4, 2, GRAY);
        c.rect(3, 12, 8, 2, GRAY);
        c.frame(3, 12, 8, 2, DARK);
    }
    c
}

/// A clock, for Recent.
fn recent_canvas() -> Canvas {
    let mut c = Canvas::new();
    c.disc(8, 8, 7, WHITE);
    c.disc(8, 8, 6, WHITE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = (x - 8) * (x - 8) + (y - 8) * (y - 8);
            if (36..=49).contains(&d) {
                c.set(x, y, BLUE);
            }
        }
    }
    c.line(8, 8, 8, 4, DARK);
    c.line(8, 8, 11, 9, DARK);
    c
}

/// A folder with a page, for Documents.
fn documents_canvas() -> Canvas {
    let mut c = folder_canvas();
    c.rect(6, 2, 7, 8, WHITE);
    c.frame(6, 2, 7, 8, DARK);
    for y in [4, 6, 8] {
        c.rect(7, y, 5, 1, BLUE);
    }
    c
}

/// A left arrow for Back (disabled: grey, as the first folder has no history).
fn back_canvas() -> Canvas {
    let mut c = Canvas::new();
    c.rect(3, 7, 9, 2, GRAY);
    c.line(3, 7, 7, 3, GRAY);
    c.line(3, 8, 7, 12, GRAY);
    c.line(4, 7, 7, 4, [170, 170, 170, 255]);
    c.line(4, 8, 7, 11, [170, 170, 170, 255]);
    c
}

/// A folder with an up arrow, for Up One Level.
fn up_canvas() -> Canvas {
    let mut c = folder_canvas();
    c.rect(7, 6, 2, 5, BLUE);
    c.line(5, 8, 8, 5, BLUE);
    c.line(8, 5, 11, 8, BLUE);
    c
}

/// A folder with a sparkle, for New Folder.
fn new_folder_canvas() -> Canvas {
    let mut c = folder_canvas();
    c.rect(9, 5, 1, 5, BLUE);
    c.rect(7, 7, 5, 1, BLUE);
    c.rect(8, 6, 3, 3, SKY);
    c
}

/// Four tiles, for Views.
fn views_canvas() -> Canvas {
    let mut c = Canvas::new();
    for (x, y) in [(1, 1), (9, 1), (1, 9), (9, 9)] {
        c.rect(x, y, 5, 5, WHITE);
        c.frame(x, y, 5, 5, DARK);
        c.rect(x + 1, y + 1, 3, 1, BLUE);
    }
    c
}

fn images() -> &'static [Image; 10] {
    static IMAGES: OnceLock<[Image; 10]> = OnceLock::new();
    IMAGES.get_or_init(|| {
        [
            folder_canvas().image(),
            page_canvas(false).image(),
            page_canvas(true).image(),
            program_canvas().image(),
            Canvas::new().image(),
            drive_canvas().image(),
            computer_canvas(false).image(),
            computer_canvas(true).image(),
            recent_canvas().image(),
            documents_canvas().image(),
        ]
    })
}

/// The 16×16 list icons, in the order the dialog uses: folder, text, image, program, generic,
/// drive.
pub fn list_images() -> ImageList {
    static LIST: OnceLock<ImageList> = OnceLock::new();
    LIST.get_or_init(|| {
        let source = images();
        let mut list = ImageList::new(16, 16);
        for image in &source[..6] {
            list.add(image);
        }
        list
    })
    .clone()
}

/// The toolbar's 16×16 images: back, up, new folder, views.
pub fn toolbar_images() -> ImageList {
    static TOOLBAR: OnceLock<ImageList> = OnceLock::new();
    TOOLBAR
        .get_or_init(|| {
            let mut list = ImageList::new(16, 16);
            list.add(&back_canvas().image());
            list.add(&up_canvas().image());
            list.add(&new_folder_canvas().image());
            list.add(&views_canvas().image());
            list
        })
        .clone()
}

/// The 16×16 folder picture shown before the Look in name.
pub fn folder_icon() -> Image {
    folder_canvas().image()
}

/// The 32×32 places-bar images: recent, desktop, documents, computer, network.
pub fn place_images() -> &'static [Image; 5] {
    static PLACES: OnceLock<[Image; 5]> = OnceLock::new();
    PLACES.get_or_init(|| {
        [
            recent_canvas().scaled(),
            computer_canvas(false).scaled(),
            documents_canvas().scaled(),
            computer_canvas(false).scaled(),
            computer_canvas(true).scaled(),
        ]
    })
}

/// The list icon index for an entry.
pub fn file_image(is_dir: bool, name: &str) -> usize {
    if is_dir {
        return 0;
    }
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "txt" | "log" | "ini" | "cfg" | "csv" => 1,
        "bmp" | "png" | "jpg" | "gif" => 2,
        "exe" | "com" | "dll" => 3,
        _ => 4,
    }
}
