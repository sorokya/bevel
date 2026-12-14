//! Original artwork for Bevel Mail, drawn from primitives at start-up. No mail product's
//! bitmap, icon or logo is copied: the envelopes, trays, folders and tool glyphs are all
//! built from rectangles, lines and discs here.

use bevel::{Color, Image, ImageList};

const CLEAR: Color = Color::new(0, 0, 0, 0);
const INK: Color = Color::rgb(0x202020);
const WHITE: Color = Color::rgb(0xffffff);
const PAPER: Color = Color::rgb(0xf8f8f4);
const SILVER: Color = Color::rgb(0xc8c8c8);
const GRAY: Color = Color::rgb(0x808080);
const DARK_GRAY: Color = Color::rgb(0x505050);
const BLUE: Color = Color::rgb(0x24559b);
const LIGHT_BLUE: Color = Color::rgb(0x8fb4e0);
const PALE_BLUE: Color = Color::rgb(0xd6e4f5);
const GOLD: Color = Color::rgb(0xd8a820);
const PALE_GOLD: Color = Color::rgb(0xf4df98);
const GREEN: Color = Color::rgb(0x2f7f3f);
const RED: Color = Color::rgb(0xc02020);
const SKIN: Color = Color::rgb(0xf0c8a0);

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

    fn wide_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        self.line(x0, y0, x1, y1, color);
        self.line(x0 + 1, y0, x1 + 1, y1, color);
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

    fn triangle(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        for row in 0..height {
            let half = (width * (height - row)) / (height * 2) + 1;
            self.fill(x + (width / 2 - half), y + row, half * 2, 1, color);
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

/// The nine large toolbar glyphs (24×24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Large {
    Create,
    Reply,
    ReplyAll,
    Forward,
    Print,
    Delete,
    SendRecv,
    Addresses,
    Find,
}

/// The list view's 16×16 glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small {
    ClosedEnvelope,
    OpenEnvelope,
    Paperclip,
    Flag,
    HighPriority,
    LowPriority,
    Contact,
}

/// The folder tree's 16×16 glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeIcon {
    Folder,
    FolderOpen,
    Inbox,
    Outbox,
    Sent,
    Deleted,
    Drafts,
    News,
    Group,
}

/// The compose window's 16×16 toolbar glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeIcon {
    Send,
    Cut,
    Copy,
    Paste,
    Undo,
    Check,
    Spelling,
    Attach,
    Priority,
}

pub fn large(icon: Large) -> Image {
    let mut b = Bitmap::new(24, 24);
    match icon {
        Large::Create => {
            envelope(&mut b, 2, 7, 17, 12, PALE_BLUE, WHITE);
            // A pencil across the envelope's lower left corner.
            b.fill(13, 16, 9, 3, GOLD);
            b.triangle(20, 15, 4, 5, SKIN);
            b.set(21, 19, INK);
        }
        Large::Reply => {
            envelope(&mut b, 6, 8, 16, 11, PALE_BLUE, WHITE);
            arrow_left(&mut b, 2, 4, 9, 8, BLUE);
        }
        Large::ReplyAll => {
            envelope(&mut b, 8, 8, 14, 11, PALE_BLUE, WHITE);
            arrow_left(&mut b, 1, 4, 7, 7, BLUE);
            arrow_left(&mut b, 5, 6, 7, 7, LIGHT_BLUE);
        }
        Large::Forward => {
            envelope(&mut b, 2, 8, 16, 11, PALE_BLUE, WHITE);
            arrow_right(&mut b, 13, 4, 9, 7, BLUE);
        }
        Large::Print => {
            b.fill(6, 3, 12, 5, WHITE);
            b.frame(6, 3, 12, 5, DARK_GRAY);
            b.fill(3, 8, 18, 9, SILVER);
            b.frame(3, 8, 18, 9, INK);
            b.fill(5, 10, 5, 2, GREEN);
            b.fill(6, 16, 12, 4, WHITE);
            b.frame(6, 16, 12, 4, DARK_GRAY);
            for y in [17, 19] {
                b.fill(8, y, 8, 1, GRAY);
            }
        }
        Large::Delete => {
            b.fill(7, 4, 10, 2, DARK_GRAY);
            b.fill(9, 2, 6, 2, SILVER);
            b.frame(5, 6, 14, 15, DARK_GRAY);
            b.fill(6, 7, 12, 13, PALE_BLUE);
            for x in [8, 11, 14] {
                b.fill(x, 9, 1, 9, SILVER);
            }
            b.line(5, 21, 18, 21, INK);
        }
        Large::SendRecv => {
            envelope(&mut b, 2, 9, 15, 11, PALE_BLUE, WHITE);
            arrow_up(&mut b, 17, 2, 5, 8, GREEN);
            arrow_down(&mut b, 17, 12, 5, 8, RED);
        }
        Large::Addresses => {
            b.fill(4, 3, 16, 18, BLUE);
            b.frame(4, 3, 16, 18, INK);
            b.fill(7, 5, 11, 14, PAPER);
            for y in [8, 11, 14] {
                b.fill(9, y, 7, 1, GRAY);
            }
            b.fill(10, 16, 5, 2, LIGHT_BLUE);
            b.fill(20, 6, 2, 4, GOLD);
            b.fill(20, 14, 2, 4, GOLD);
        }
        Large::Find => {
            b.fill(3, 3, 12, 15, PAPER);
            b.frame(3, 3, 12, 15, GRAY);
            for y in [7, 10, 13] {
                b.fill(5, y, 8, 1, SILVER);
            }
            b.disc(15, 15, 5, PALE_BLUE);
            for (x, y) in ring(15, 15, 5) {
                b.set(x, y, BLUE);
            }
            b.wide_line(18, 18, 22, 22, DARK_GRAY);
        }
    }
    b.image()
}

pub fn small(icon: Small) -> Image {
    let mut b = Bitmap::new(16, 16);
    match icon {
        Small::ClosedEnvelope => envelope(&mut b, 2, 4, 12, 9, PALE_BLUE, WHITE),
        Small::OpenEnvelope => {
            b.fill(2, 7, 12, 6, WHITE);
            b.frame(2, 7, 12, 6, DARK_GRAY);
            b.line(2, 7, 8, 11, GRAY);
            b.line(13, 7, 8, 11, GRAY);
            b.fill(2, 4, 12, 3, PALE_BLUE);
            b.frame(2, 4, 12, 3, GRAY);
        }
        Small::Paperclip => {
            b.wide_line(5, 12, 12, 5, GRAY);
            b.wide_line(12, 5, 13, 6, GRAY);
            b.line(4, 11, 9, 6, SILVER);
            b.line(9, 12, 13, 8, SILVER);
        }
        Small::Flag => {
            b.fill(4, 3, 1, 11, INK);
            b.fill(5, 3, 7, 5, RED);
            b.fill(5, 4, 5, 3, Color::rgb(0xe05050));
        }
        Small::HighPriority => {
            b.disc(8, 8, 6, RED);
            b.fill(7, 4, 2, 5, WHITE);
            b.fill(7, 10, 2, 2, WHITE);
        }
        Small::LowPriority => {
            b.disc(8, 8, 6, PALE_BLUE);
            b.triangle(5, 9, 6, 4, BLUE);
            b.fill(7, 4, 2, 5, BLUE);
        }
        Small::Contact => {
            b.disc(8, 5, 3, SKIN);
            b.fill(4, 9, 9, 4, BLUE);
            b.fill(5, 8, 7, 2, BLUE);
        }
    }
    b.image()
}

pub fn tree(icon: TreeIcon) -> Image {
    let mut b = Bitmap::new(16, 16);
    match icon {
        TreeIcon::Folder => folder(&mut b, 2, 4, false),
        TreeIcon::FolderOpen => folder(&mut b, 2, 4, true),
        TreeIcon::Inbox => tray(&mut b, GOLD, true),
        TreeIcon::Outbox => tray(&mut b, LIGHT_BLUE, false),
        TreeIcon::Sent => {
            envelope(&mut b, 2, 4, 12, 9, PALE_BLUE, WHITE);
            b.line(7, 8, 9, 10, GREEN);
            b.line(9, 10, 12, 6, GREEN);
        }
        TreeIcon::Deleted => {
            b.fill(4, 3, 8, 2, SILVER);
            b.frame(3, 5, 10, 9, DARK_GRAY);
            b.fill(4, 6, 8, 7, PALE_BLUE);
            b.fill(6, 7, 1, 5, SILVER);
            b.fill(9, 7, 1, 5, SILVER);
        }
        TreeIcon::Drafts => {
            b.fill(3, 2, 9, 11, PAPER);
            b.frame(3, 2, 9, 11, GRAY);
            for y in [5, 8, 11] {
                b.fill(5, y, 5, 1, SILVER);
            }
            b.fill(10, 9, 5, 2, GOLD);
        }
        TreeIcon::News => {
            b.disc(8, 8, 6, LIGHT_BLUE);
            for (x, y) in ring(8, 8, 6) {
                b.set(x, y, BLUE);
            }
            b.line(8, 2, 8, 14, BLUE);
            b.fill(2, 7, 13, 1, BLUE);
            b.fill(3, 4, 11, 1, PALE_BLUE);
            b.fill(3, 11, 11, 1, PALE_BLUE);
        }
        TreeIcon::Group => {
            b.fill(2, 3, 10, 9, PAPER);
            b.frame(2, 3, 10, 9, GRAY);
            b.fill(4, 5, 10, 9, PAPER);
            b.frame(4, 5, 10, 9, DARK_GRAY);
            for y in [8, 10, 12] {
                b.fill(6, y, 6, 1, SILVER);
            }
        }
    }
    b.image()
}

pub fn compose_large(icon: ComposeIcon) -> Image {
    let mut b = Bitmap::new(24, 24);
    match icon {
        ComposeIcon::Send => {
            envelope(&mut b, 2, 8, 18, 12, PALE_BLUE, WHITE);
            arrow_up(&mut b, 16, 2, 6, 9, GREEN);
        }
        ComposeIcon::Cut => {
            b.disc(6, 18, 3, SILVER);
            b.disc(17, 18, 3, SILVER);
            b.line(8, 15, 20, 4, DARK_GRAY);
            b.line(16, 15, 4, 4, DARK_GRAY);
        }
        ComposeIcon::Copy => {
            b.fill(4, 7, 12, 14, PAPER);
            b.frame(4, 7, 12, 14, GRAY);
            b.fill(8, 3, 12, 14, PAPER);
            b.frame(8, 3, 12, 14, DARK_GRAY);
            for y in [7, 10, 13] {
                b.fill(10, y, 8, 1, SILVER);
            }
        }
        ComposeIcon::Paste => {
            b.fill(5, 3, 14, 4, GOLD);
            b.frame(7, 3, 10, 3, INK);
            b.fill(4, 6, 16, 15, PAPER);
            b.frame(4, 6, 16, 15, DARK_GRAY);
            for y in [10, 13, 16] {
                b.fill(7, y, 10, 1, SILVER);
            }
        }
        ComposeIcon::Undo => {
            b.line(3, 9, 12, 9, BLUE);
            b.line(12, 9, 16, 13, BLUE);
            b.line(16, 13, 16, 17, BLUE);
            b.line(4, 6, 3, 9, BLUE);
            b.line(4, 12, 3, 9, BLUE);
            b.fill(16, 15, 2, 3, BLUE);
        }
        ComposeIcon::Check => {
            b.line(2, 12, 7, 18, GREEN);
            b.wide_line(7, 18, 21, 4, GREEN);
        }
        ComposeIcon::Spelling => {
            b.fill(3, 3, 15, 15, PAPER);
            b.frame(3, 3, 15, 15, GRAY);
            b.line(6, 14, 9, 6, BLUE);
            b.line(9, 6, 12, 14, BLUE);
            b.fill(7, 11, 5, 1, BLUE);
            b.line(15, 14, 18, 10, RED);
            b.line(18, 10, 18, 14, RED);
        }
        ComposeIcon::Attach => {
            b.wide_line(7, 18, 18, 7, GRAY);
            b.wide_line(18, 7, 19, 9, GRAY);
            b.line(5, 16, 13, 8, SILVER);
            b.line(13, 18, 19, 12, SILVER);
        }
        ComposeIcon::Priority => {
            b.disc(12, 12, 9, GOLD);
            b.fill(11, 5, 3, 9, INK);
            b.fill(11, 16, 3, 3, INK);
        }
    }
    b.image()
}

/// A formatting-bar glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatIcon {
    Bold,
    Italic,
    Underline,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Bullets,
}

pub fn format(icon: FormatIcon) -> Image {
    let mut b = Bitmap::new(16, 16);
    match icon {
        FormatIcon::Bold => {
            b.fill(4, 3, 6, 2, INK);
            b.fill(4, 7, 5, 2, INK);
            b.fill(4, 11, 6, 2, INK);
            b.fill(4, 3, 2, 10, INK);
            b.fill(10, 5, 2, 2, INK);
            b.fill(10, 9, 2, 2, INK);
        }
        FormatIcon::Italic => {
            b.fill(6, 3, 7, 2, INK);
            b.fill(3, 11, 7, 2, INK);
            b.line(10, 3, 7, 12, INK);
            b.line(11, 3, 8, 12, INK);
        }
        FormatIcon::Underline => {
            b.fill(4, 3, 2, 8, INK);
            b.fill(10, 3, 2, 8, INK);
            b.fill(5, 10, 6, 2, INK);
            b.fill(3, 14, 10, 1, INK);
        }
        FormatIcon::AlignLeft => {
            for (y, w) in [(4, 10), (7, 7), (10, 10), (13, 7)] {
                b.fill(3, y, w, 1, INK);
            }
        }
        FormatIcon::AlignCenter => {
            for (y, w) in [(4, 10), (7, 7), (10, 10), (13, 7)] {
                b.fill(8 - w / 2, y, w, 1, INK);
            }
        }
        FormatIcon::AlignRight => {
            for (y, w) in [(4, 10), (7, 7), (10, 10), (13, 7)] {
                b.fill(13 - w, y, w, 1, INK);
            }
        }
        FormatIcon::Bullets => {
            for y in [4, 8, 12] {
                b.disc(3, y, 1, INK);
                b.fill(6, y, 8, 1, INK);
            }
        }
    }
    b.image()
}

pub fn compose_toolbar_images() -> ImageList {
    let mut list = ImageList::new(24, 24);
    for icon in [
        ComposeIcon::Send,
        ComposeIcon::Cut,
        ComposeIcon::Copy,
        ComposeIcon::Paste,
        ComposeIcon::Undo,
        ComposeIcon::Check,
        ComposeIcon::Spelling,
        ComposeIcon::Attach,
        ComposeIcon::Priority,
    ] {
        list.add(&compose_large(icon));
    }
    list
}

pub fn format_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for icon in [
        FormatIcon::Bold,
        FormatIcon::Italic,
        FormatIcon::Underline,
        FormatIcon::AlignLeft,
        FormatIcon::AlignCenter,
        FormatIcon::AlignRight,
        FormatIcon::Bullets,
    ] {
        list.add(&format(icon));
    }
    list
}

/// The indexes in [`compose_toolbar_images`].
pub mod compose_toolbar_index {
    pub const SEND: usize = 0;
    pub const CUT: usize = 1;
    pub const COPY: usize = 2;
    pub const PASTE: usize = 3;
    pub const UNDO: usize = 4;
    pub const CHECK: usize = 5;
    pub const SPELLING: usize = 6;
    pub const ATTACH: usize = 7;
    pub const PRIORITY: usize = 8;
}

/// The indexes in [`format_images`].
pub mod format_index {
    pub const BOLD: usize = 0;
    pub const ITALIC: usize = 1;
    pub const UNDERLINE: usize = 2;
    pub const ALIGN_LEFT: usize = 3;
    pub const ALIGN_CENTER: usize = 4;
    pub const ALIGN_RIGHT: usize = 5;
    pub const BULLETS: usize = 6;
}

/// The caption icon: a blue envelope with a gold notch.
pub fn app_icon() -> Image {
    let mut b = Bitmap::new(32, 32);
    b.fill(3, 7, 26, 18, PALE_BLUE);
    b.frame(3, 7, 26, 18, INK);
    b.line(3, 7, 16, 18, BLUE);
    b.line(28, 7, 16, 18, BLUE);
    b.fill(6, 21, 20, 2, LIGHT_BLUE);
    b.disc(24, 23, 3, GOLD);
    b.image()
}

pub fn toolbar_images() -> ImageList {
    let mut list = ImageList::new(24, 24);
    for icon in [
        Large::Create,
        Large::Reply,
        Large::ReplyAll,
        Large::Forward,
        Large::Print,
        Large::Delete,
        Large::SendRecv,
        Large::Addresses,
        Large::Find,
    ] {
        list.add(&large(icon));
    }
    list
}

pub fn list_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for icon in [
        Small::ClosedEnvelope,
        Small::OpenEnvelope,
        Small::Paperclip,
        Small::Flag,
        Small::HighPriority,
        Small::LowPriority,
        Small::Contact,
    ] {
        list.add(&small(icon));
    }
    list
}

pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for icon in [
        TreeIcon::Folder,
        TreeIcon::FolderOpen,
        TreeIcon::Inbox,
        TreeIcon::Outbox,
        TreeIcon::Sent,
        TreeIcon::Deleted,
        TreeIcon::Drafts,
        TreeIcon::News,
        TreeIcon::Group,
    ] {
        list.add(&tree(icon));
    }
    list
}

/// The indexes in [`list_images`].
pub mod small_index {
    pub const CLOSED: usize = 0;
    pub const OPEN: usize = 1;
    pub const PAPERCLIP: usize = 2;
    pub const FLAG: usize = 3;
    pub const HIGH: usize = 4;
    pub const LOW: usize = 5;
    pub const CONTACT: usize = 6;
}

/// The indexes in [`tree_images`].
pub mod tree_index {
    pub const FOLDER: usize = 0;
    pub const FOLDER_OPEN: usize = 1;
    pub const INBOX: usize = 2;
    pub const OUTBOX: usize = 3;
    pub const SENT: usize = 4;
    pub const DELETED: usize = 5;
    pub const DRAFTS: usize = 6;
    pub const NEWS: usize = 7;
    pub const GROUP: usize = 8;
}

/// The indexes in [`toolbar_images`].
pub mod toolbar_index {
    pub const CREATE: usize = 0;
    pub const REPLY: usize = 1;
    pub const REPLY_ALL: usize = 2;
    pub const FORWARD: usize = 3;
    pub const PRINT: usize = 4;
    pub const DELETE: usize = 5;
    pub const SEND_RECV: usize = 6;
    pub const ADDRESSES: usize = 7;
    pub const FIND: usize = 8;
}

fn envelope(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32, fill: Color, face: Color) {
    b.fill(x, y, width, height, fill);
    b.frame(x, y, width, height, INK);
    b.line(x + 1, y + 1, x + width / 2, y + height / 2, GRAY);
    b.line(x + width - 2, y + 1, x + width / 2, y + height / 2, GRAY);
    b.fill(x + 2, y + height - 3, width - 4, 1, face);
}

fn folder(b: &mut Bitmap, x: i32, y: i32, open: bool) {
    b.fill(x, y, 5, 2, GOLD);
    b.fill(x + 4, y + 1, 8, 2, GOLD);
    b.fill(x, y + 2, 12, 9, PALE_GOLD);
    b.frame(x, y + 2, 12, 9, DARK_GRAY);
    if open {
        b.fill(x + 2, y + 4, 11, 7, PALE_GOLD);
        b.frame(x + 2, y + 4, 11, 7, GOLD);
        b.fill(x, y + 4, 2, 7, WHITE);
    }
}

fn tray(b: &mut Bitmap, tray_color: Color, down: bool) {
    b.fill(2, 7, 12, 7, tray_color);
    b.frame(2, 7, 12, 7, INK);
    b.fill(2, 5, 12, 2, PALE_GOLD);
    b.fill(5, 9, 6, 3, WHITE);
    if down {
        b.fill(7, 9, 2, 2, BLUE);
        b.triangle(5, 11, 6, 3, BLUE);
    } else {
        b.fill(7, 11, 2, 2, BLUE);
        b.triangle(5, 7, 6, 3, BLUE);
    }
}

fn arrow_left(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32, color: Color) {
    b.triangle(x, y, width, height, color);
    b.fill(x + width - 1, y + height / 2 - 1, 3, 2, color);
}

fn arrow_right(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32, color: Color) {
    b.triangle(x, y, width, height, color);
    b.fill(x - 1, y + height / 2 - 1, 3, 2, color);
}

fn arrow_up(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32, color: Color) {
    for row in 0..height / 2 {
        b.fill(x + row, y + row, width - row * 2, 1, color);
    }
    b.fill(x + width / 2 - 1, y, 2, height, color);
}

fn arrow_down(b: &mut Bitmap, x: i32, y: i32, width: i32, height: i32, color: Color) {
    for row in 0..height / 2 {
        b.fill(x + row, y + height - 1 - row, width - row * 2, 1, color);
    }
    b.fill(x + width / 2 - 1, y, 2, height, color);
}

fn ring(cx: i32, cy: i32, radius: i32) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            let d = (x - cx).pow(2) + (y - cy).pow(2);
            if d <= radius * radius && d > (radius - 1) * (radius - 1) {
                points.push((x, y));
            }
        }
    }
    points
}
