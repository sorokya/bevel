//! Original 16×16 stand-in glyphs for the toolbars, trees and toolbox, drawn from
//! primitives in code.
//!
//! No icon, logo or splash art is copied from any product: these are deliberately plain
//! symbols (pages, folders, bars, an arrow) that only have to read at a glance in a 16 px
//! toolbar slot. The shapes follow the *roles* of a 2002 IDE's buttons, not its artwork.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const NEW_PROJECT: usize = 0;
    pub const NEW_FILE: usize = 1;
    pub const OPEN: usize = 2;
    pub const SAVE: usize = 3;
    pub const SAVE_ALL: usize = 4;
    pub const CUT: usize = 5;
    pub const COPY: usize = 6;
    pub const PASTE: usize = 7;
    pub const UNDO: usize = 8;
    pub const REDO: usize = 9;
    pub const START: usize = 10;
    pub const BREAK: usize = 11;
    pub const STOP: usize = 12;
    pub const BUILD: usize = 13;
    pub const BUILD_SELECTION: usize = 14;
    pub const CANCEL_BUILD: usize = 15;
    pub const SOLUTION: usize = 16;
    pub const PROJECT: usize = 17;
    pub const REFERENCE: usize = 18;
    pub const CS: usize = 19;
    pub const FORM: usize = 20;
    pub const CLASS: usize = 21;
    pub const FOLDER: usize = 22;
    pub const CATEGORIZED: usize = 23;
    pub const ALPHABETIC: usize = 24;
    pub const EVENT: usize = 25;
    pub const PROPERTIES: usize = 26;
    pub const TOOLBOX: usize = 27;
    pub const SERVER: usize = 28;
    pub const OUTPUT: usize = 29;
    pub const TASK: usize = 30;
    pub const FIND: usize = 31;
    pub const DESIGN: usize = 32;
    pub const CODE: usize = 33;
    pub const LINK: usize = 34;
    pub const HELP: usize = 35;
    pub const TIMER: usize = 36;
    pub const VIEW_LARGE: usize = 37;
    pub const VIEW_SMALL: usize = 38;
    pub const STEP_INTO: usize = 39;
    pub const STEP_OVER: usize = 40;
    pub const STEP_OUT: usize = 41;
    pub const NEXT_STATEMENT: usize = 42;
    pub const RESTART: usize = 43;
    pub const BREAK_ALL: usize = 44;
    pub const MENU: usize = 45;
    /// The first of the eighteen member glyphs (six kinds × three access overlays), in
    /// kind-major order: class, method, field, property, event, namespace.
    pub const MEMBER_BASE: usize = 46;
    /// The Class View's Sort By drop-down glyph (a short list with a downward arrow).
    pub const SORT: usize = 64;
    /// The Task List's red build-error badge.
    pub const ERROR: usize = 65;
    /// The Task List's yellow build-warning badge.
    pub const WARNING: usize = 66;
    /// Dynamic Help's Contents button: an open book.
    pub const BOOK: usize = 67;
    /// Dynamic Help's Index button: a short list.
    pub const INDEX_LIST: usize = 68;
    /// Search: a magnifier.
    pub const SEARCH: usize = 69;
    /// Topic history: left and right arrows.
    pub const BACK: usize = 70;
    pub const FORWARD: usize = 71;
    /// The Layout toolbar's glyphs, in the Format menu's command order.
    pub const ALIGN_TO_GRID: usize = 72;
    pub const ALIGN_LEFTS: usize = 73;
    pub const ALIGN_CENTERS: usize = 74;
    pub const ALIGN_RIGHTS: usize = 75;
    pub const ALIGN_TOPS: usize = 76;
    pub const ALIGN_MIDDLES: usize = 77;
    pub const ALIGN_BOTTOMS: usize = 78;
    pub const SAME_WIDTH: usize = 79;
    pub const SAME_HEIGHT: usize = 80;
    pub const SAME_SIZE: usize = 81;
    pub const SIZE_TO_GRID: usize = 82;
    pub const H_SPACE_EQUAL: usize = 83;
    pub const H_SPACE_INCREASE: usize = 84;
    pub const H_SPACE_DECREASE: usize = 85;
    pub const H_SPACE_REMOVE: usize = 86;
    pub const V_SPACE_EQUAL: usize = 87;
    pub const V_SPACE_INCREASE: usize = 88;
    pub const V_SPACE_DECREASE: usize = 89;
    pub const V_SPACE_REMOVE: usize = 90;
    pub const CENTER_HORIZONTALLY: usize = 91;
    pub const CENTER_VERTICALLY: usize = 92;
    pub const BRING_TO_FRONT: usize = 93;
    pub const SEND_TO_BACK: usize = 94;
    /// The Layout toolbar's Tab Order check button.
    pub const TAB_ORDER: usize = 95;
}

/// The image for a browsable member: the kind's base symbol with an access overlay in the
/// lower-right corner. Published uses the public overlay.
pub fn member_image(kind: crate::outline::Kind, access: crate::outline::Access) -> usize {
    let kind = match kind {
        crate::outline::Kind::Class => 0,
        crate::outline::Kind::Method => 1,
        crate::outline::Kind::Field => 2,
        crate::outline::Kind::Property => 3,
        crate::outline::Kind::Event => 4,
        crate::outline::Kind::Namespace => 5,
    };
    let access = match access {
        crate::outline::Access::Public | crate::outline::Access::Published => 0,
        crate::outline::Access::Protected => 1,
        crate::outline::Access::Private => 2,
    };
    icon::MEMBER_BASE + kind * 3 + access
}

const CLEAR: Color = Color::new(0, 0, 0, 0);
const BLACK: Color = Color::rgb(0x000000);
const WHITE: Color = Color::rgb(0xffffff);
const GRAY: Color = Color::rgb(0x808080);
const SILVER: Color = Color::rgb(0xc0c0c0);
const DARK: Color = Color::rgb(0x404040);
const YELLOW: Color = Color::rgb(0xffff00);
const NAVY: Color = Color::rgb(0x000080);
const BLUE: Color = Color::rgb(0x0000ff);
const RED: Color = Color::rgb(0xff0000);
const GREEN: Color = Color::rgb(0x008000);
const TEAL: Color = Color::rgb(0x008080);
const PURPLE: Color = Color::rgb(0x800080);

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

    /// A right-pointing triangle with its left edge at `x`.
    fn play(&mut self, x: i32, y: i32, height: i32, color: Color) {
        let half = height / 2;
        for row in 0..height {
            let inset = (row - half).abs();
            let width = (half - inset).max(0) + 1;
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

/// The image list every toolbar, tree and toolbox uses.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in glyphs() {
        list.add(&glyph);
    }
    list
}

fn glyphs() -> Vec<Image> {
    let builders: [fn() -> Glyph; 46] = [
        glyph_new_project,
        glyph_new_file,
        glyph_open,
        glyph_save,
        glyph_save_all,
        glyph_cut,
        glyph_copy,
        glyph_paste,
        glyph_undo,
        glyph_redo,
        glyph_start,
        glyph_break,
        glyph_stop,
        glyph_build,
        glyph_build_selection,
        glyph_cancel_build,
        glyph_solution,
        glyph_project,
        glyph_reference,
        glyph_cs,
        glyph_form,
        glyph_class,
        glyph_folder,
        glyph_categorized,
        glyph_alphabetic,
        glyph_event,
        glyph_properties,
        glyph_toolbox,
        glyph_server,
        glyph_output,
        glyph_task,
        glyph_find,
        glyph_design,
        glyph_code,
        glyph_link,
        glyph_help,
        glyph_timer,
        glyph_view_large,
        glyph_view_small,
        glyph_step_into,
        glyph_step_over,
        glyph_step_out,
        glyph_next_statement,
        glyph_restart,
        glyph_break_all,
        glyph_menu,
    ];
    let mut images: Vec<Image> = builders.into_iter().map(|build| build().image()).collect();
    for kind in [
        crate::outline::Kind::Class,
        crate::outline::Kind::Method,
        crate::outline::Kind::Field,
        crate::outline::Kind::Property,
        crate::outline::Kind::Event,
        crate::outline::Kind::Namespace,
    ] {
        for access in [
            crate::outline::Access::Public,
            crate::outline::Access::Protected,
            crate::outline::Access::Private,
        ] {
            images.push(member_glyph(kind, access).image());
        }
    }
    images.push(glyph_sort().image());
    images.push(glyph_error().image());
    images.push(glyph_warning().image());
    images.push(glyph_book().image());
    images.push(glyph_index_list().image());
    images.push(glyph_search().image());
    images.push(glyph_back().image());
    images.push(glyph_forward().image());
    for build in [
        glyph_align_to_grid,
        glyph_align_lefts,
        glyph_align_centers,
        glyph_align_rights,
        glyph_align_tops,
        glyph_align_middles,
        glyph_align_bottoms,
        glyph_same_width,
        glyph_same_height,
        glyph_same_size,
        glyph_size_to_grid,
        glyph_h_space_equal,
        glyph_h_space_increase,
        glyph_h_space_decrease,
        glyph_h_space_remove,
        glyph_v_space_equal,
        glyph_v_space_increase,
        glyph_v_space_decrease,
        glyph_v_space_remove,
        glyph_center_horizontally,
        glyph_center_vertically,
        glyph_bring_to_front,
        glyph_send_to_back,
        glyph_tab_order,
    ] {
        images.push(build().image());
    }
    images
}

/// The Class View's Sort By glyph: three text rows of decreasing width beside a downward
/// arrow, drawn from primitives rather than letters or a product icon.
fn glyph_sort() -> Glyph {
    let mut g = Glyph::new();
    for (row, width) in [(3, 7), (7, 5), (11, 3)] {
        g.fill(2, row, 2, 2, NAVY);
        g.fill(5, row, width, 1, BLACK);
        g.fill(5, row + 2, (width - 2).max(1), 1, GRAY);
    }
    g.fill(13, 2, 1, 9, BLACK);
    g.line((11, 9), (13, 12), BLACK);
    g.line((15, 9), (13, 12), BLACK);
    g
}

/// A small rectangle for the layout glyphs: a blue frame around a silver face.
fn layout_box(g: &mut Glyph, x: i32, y: i32, width: i32, height: i32) {
    g.frame(x, y, width, height, BLUE);
    if width > 2 && height > 2 {
        g.fill(x + 1, y + 1, width - 2, height - 2, SILVER);
    }
}

/// A double-headed horizontal arrow between two x positions.
fn layout_h_arrow(g: &mut Glyph, y: i32, from: i32, to: i32) {
    if to <= from {
        return;
    }
    g.fill(from, y, to - from + 1, 1, BLACK);
    g.set(from + 1, y - 1, BLACK);
    g.set(from + 1, y + 1, BLACK);
    g.set(to - 1, y - 1, BLACK);
    g.set(to - 1, y + 1, BLACK);
}

/// A double-headed vertical arrow between two y positions.
fn layout_v_arrow(g: &mut Glyph, x: i32, from: i32, to: i32) {
    if to <= from {
        return;
    }
    g.fill(x, from, 1, to - from + 1, BLACK);
    g.set(x - 1, from + 1, BLACK);
    g.set(x + 1, from + 1, BLACK);
    g.set(x - 1, to - 1, BLACK);
    g.set(x + 1, to - 1, BLACK);
}

fn glyph_align_to_grid() -> Glyph {
    let mut g = Glyph::new();
    for y in [1, 6, 11] {
        for x in [1, 6, 11] {
            g.fill(x, y, 1, 1, SILVER);
        }
    }
    layout_box(&mut g, 6, 6, 7, 5);
    g.fill(2, 12, 2, 2, BLUE);
    g.line((4, 12), (7, 9), BLUE);
    g
}

fn glyph_align_lefts() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 2, 1, 12, BLUE);
    layout_box(&mut g, 5, 3, 9, 4);
    layout_box(&mut g, 5, 9, 6, 4);
    g
}

fn glyph_align_centers() -> Glyph {
    let mut g = Glyph::new();
    g.fill(8, 2, 1, 12, BLUE);
    layout_box(&mut g, 3, 3, 11, 4);
    layout_box(&mut g, 5, 9, 7, 4);
    g
}

fn glyph_align_rights() -> Glyph {
    let mut g = Glyph::new();
    g.fill(14, 2, 1, 12, BLUE);
    layout_box(&mut g, 5, 3, 9, 4);
    layout_box(&mut g, 8, 9, 6, 4);
    g
}

fn glyph_align_tops() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 2, 12, 1, BLUE);
    layout_box(&mut g, 3, 5, 4, 9);
    layout_box(&mut g, 9, 5, 4, 6);
    g
}

fn glyph_align_middles() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 8, 12, 1, BLUE);
    layout_box(&mut g, 3, 4, 4, 9);
    layout_box(&mut g, 9, 6, 4, 5);
    g
}

fn glyph_align_bottoms() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 14, 12, 1, BLUE);
    layout_box(&mut g, 3, 3, 4, 11);
    layout_box(&mut g, 9, 8, 4, 6);
    g
}

fn glyph_same_width() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 2, 12, 4);
    layout_box(&mut g, 2, 10, 12, 4);
    layout_h_arrow(&mut g, 8, 2, 13);
    g
}

fn glyph_same_height() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 2, 4, 12);
    layout_box(&mut g, 10, 2, 4, 12);
    layout_v_arrow(&mut g, 8, 2, 13);
    g
}

fn glyph_same_size() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 1, 4, 6, 6);
    layout_box(&mut g, 9, 4, 6, 6);
    layout_h_arrow(&mut g, 13, 1, 14);
    g
}

fn glyph_size_to_grid() -> Glyph {
    let mut g = Glyph::new();
    for y in [2, 7, 12] {
        for x in [2, 7, 12] {
            g.set(x, y, SILVER);
        }
    }
    layout_box(&mut g, 2, 2, 11, 6);
    g.fill(2, 10, 11, 1, BLUE);
    g.fill(12, 2, 1, 10, BLUE);
    g
}

fn glyph_h_space_equal() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 1, 2, 4, 8);
    layout_box(&mut g, 6, 2, 4, 8);
    layout_box(&mut g, 11, 2, 4, 8);
    layout_h_arrow(&mut g, 13, 1, 14);
    g
}

fn glyph_h_space_increase() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 1, 2, 4, 8);
    layout_box(&mut g, 11, 2, 4, 8);
    layout_h_arrow(&mut g, 13, 3, 12);
    g.fill(7, 9, 1, 2, BLACK);
    g
}

fn glyph_h_space_decrease() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 1, 2, 4, 8);
    layout_box(&mut g, 11, 2, 4, 8);
    g.fill(5, 13, 2, 1, BLACK);
    g.set(5, 12, BLACK);
    g.set(5, 14, BLACK);
    g.fill(9, 13, 2, 1, BLACK);
    g.set(10, 12, BLACK);
    g.set(10, 14, BLACK);
    g.fill(7, 13, 1, 1, BLACK);
    g
}

fn glyph_h_space_remove() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 1, 2, 6, 8);
    layout_box(&mut g, 9, 2, 6, 8);
    g.fill(7, 5, 2, 1, BLUE);
    g
}

fn glyph_v_space_equal() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 1, 8, 4);
    layout_box(&mut g, 2, 6, 8, 4);
    layout_box(&mut g, 2, 11, 8, 4);
    layout_v_arrow(&mut g, 13, 1, 14);
    g
}

fn glyph_v_space_increase() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 1, 8, 4);
    layout_box(&mut g, 2, 11, 8, 4);
    layout_v_arrow(&mut g, 13, 3, 12);
    g.fill(9, 7, 2, 1, BLACK);
    g
}

fn glyph_v_space_decrease() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 1, 8, 4);
    layout_box(&mut g, 2, 11, 8, 4);
    g.fill(13, 5, 1, 2, BLACK);
    g.set(12, 5, BLACK);
    g.set(14, 5, BLACK);
    g.fill(13, 9, 1, 2, BLACK);
    g.set(12, 10, BLACK);
    g.set(14, 10, BLACK);
    g.set(13, 7, BLACK);
    g
}

fn glyph_v_space_remove() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 1, 8, 6);
    layout_box(&mut g, 2, 9, 8, 6);
    g.fill(5, 7, 1, 2, BLUE);
    g
}

fn glyph_center_horizontally() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, GRAY);
    g.fill(7, 4, 3, 8, BLUE);
    g.fill(3, 8, 2, 1, BLACK);
    g.set(3, 7, BLACK);
    g.set(3, 9, BLACK);
    g.fill(11, 8, 2, 1, BLACK);
    g.set(12, 7, BLACK);
    g.set(12, 9, BLACK);
    g
}

fn glyph_center_vertically() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, GRAY);
    g.fill(4, 7, 8, 3, BLUE);
    g.fill(8, 4, 1, 1, BLACK);
    g.set(7, 4, BLACK);
    g.set(9, 4, BLACK);
    g.fill(8, 11, 1, 1, BLACK);
    g.set(7, 11, BLACK);
    g.set(9, 11, BLACK);
    g
}

fn glyph_bring_to_front() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 3, 9, 8, GRAY);
    g.frame(6, 6, 8, 8, GRAY);
    layout_box(&mut g, 4, 4, 9, 8);
    g.fill(10, 1, 2, 3, BLACK);
    g.line((11, 1), (8, 4), BLACK);
    g.line((11, 1), (14, 4), BLACK);
    g
}

fn glyph_send_to_back() -> Glyph {
    let mut g = Glyph::new();
    layout_box(&mut g, 2, 2, 9, 8);
    g.frame(5, 5, 9, 8, GRAY);
    g.frame(9, 8, 6, 6, GRAY);
    g.fill(10, 12, 2, 3, BLACK);
    g.line((11, 12), (8, 9), BLACK);
    g.line((11, 12), (14, 9), BLACK);
    g
}

/// The Tab Order button: a form outline with three small numbered (dot-counted) boxes.
fn glyph_tab_order() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, GRAY);
    g.fill(2, 3, 12, 2, SILVER);
    for (index, (x, y)) in [(2, 5), (7, 8), (11, 11)].into_iter().enumerate() {
        g.fill(x, y, 4, 4, BLUE);
        g.frame(x, y, 4, 4, BLACK);
        for dot in 0..=index {
            g.set(x + 1 + dot as i32 % 2, y + 1 + dot as i32 / 2, WHITE);
        }
    }
    g
}

/// A red round badge with a white cross: a build error.
fn glyph_error() -> Glyph {
    let mut g = Glyph::new();
    let red = Color::rgb(0xb0_00_00);
    let dark = Color::rgb(0x60_00_00);
    for y in 1..15 {
        for x in 1..15 {
            let dx = x - 8;
            let dy = y - 8;
            let d2 = dx * dx + dy * dy;
            if d2 <= 38 {
                g.set(x, y, if d2 >= 26 { dark } else { red });
            }
        }
    }
    g.line((5, 5), (10, 10), WHITE);
    g.line((10, 5), (5, 10), WHITE);
    g
}

/// A yellow warning triangle with a black exclamation mark.
fn glyph_warning() -> Glyph {
    let mut g = Glyph::new();
    let amber = Color::rgb(0xff_d0_00);
    for row in 0..13 {
        let width = row + 1;
        let x = 8 - width / 2;
        g.fill(x, 2 + row, width, 1, if row < 1 { BLACK } else { amber });
    }
    g.fill(7, 5, 2, 5, BLACK);
    g.fill(7, 11, 2, 2, BLACK);
    g
}

/// A member's 16×16 base symbol plus the access badge. Original shapes only: a class box, a
/// method box with a parameter slot, a field dot, a property key, an event bolt and a
/// namespace folder, with a green public dot, yellow protected diamond or red private square.
fn member_glyph(kind: crate::outline::Kind, access: crate::outline::Access) -> Glyph {
    let mut g = Glyph::new();
    match kind {
        crate::outline::Kind::Class => {
            g.frame(1, 2, 13, 11, BLACK);
            g.fill(2, 3, 11, 9, WHITE);
            g.fill(2, 3, 11, 2, PURPLE);
            g.fill(2, 8, 11, 1, SILVER);
        }
        crate::outline::Kind::Method => {
            g.frame(2, 3, 12, 10, NAVY);
            g.fill(3, 4, 10, 8, WHITE);
            g.fill(4, 7, 8, 1, BLUE);
            g.fill(4, 9, 5, 1, SILVER);
        }
        crate::outline::Kind::Field => {
            g.frame(3, 3, 10, 10, GREEN);
            g.fill(4, 4, 8, 8, WHITE);
            g.fill(7, 7, 2, 2, GREEN);
        }
        crate::outline::Kind::Property => {
            g.frame(2, 4, 10, 9, NAVY);
            g.fill(3, 5, 8, 7, WHITE);
            g.fill(4, 7, 6, 1, SILVER);
            g.fill(11, 9, 4, 1, YELLOW);
            g.fill(11, 9, 1, 3, YELLOW);
            g.fill(13, 10, 1, 1, YELLOW);
        }
        crate::outline::Kind::Event => {
            g.line((9, 1), (4, 8), YELLOW);
            g.line((4, 8), (8, 8), YELLOW);
            g.line((8, 8), (6, 14), YELLOW);
            g.line((6, 14), (12, 6), YELLOW);
            g.line((12, 6), (8, 6), YELLOW);
            g.line((8, 6), (9, 1), YELLOW);
        }
        crate::outline::Kind::Namespace => {
            g.fill(1, 4, 14, 10, YELLOW);
            g.frame(1, 4, 14, 10, BLACK);
            g.fill(1, 2, 6, 3, YELLOW);
            g.frame(1, 2, 6, 3, BLACK);
            g.fill(2, 6, 12, 1, WHITE);
        }
    }
    g.fill(10, 10, 5, 5, WHITE);
    match access {
        crate::outline::Access::Public | crate::outline::Access::Published => {
            g.fill(11, 11, 3, 3, GREEN);
            g.set(11, 11, WHITE);
        }
        crate::outline::Access::Protected => {
            g.fill(12, 10, 1, 1, YELLOW);
            g.fill(11, 11, 3, 1, YELLOW);
            g.fill(11, 12, 3, 1, YELLOW);
            g.fill(12, 13, 1, 1, YELLOW);
        }
        crate::outline::Access::Private => {
            g.fill(11, 11, 3, 3, RED);
            g.fill(11, 11, 1, 1, WHITE);
        }
    }
    g
}

/// A page with a folded top-right corner, the base of the file glyphs.
fn page(glyph: &mut Glyph, fill: Color) {
    glyph.frame(3, 1, 10, 14, BLACK);
    glyph.fill(4, 2, 8, 12, fill);
    glyph.line((9, 2), (12, 5), BLACK);
    glyph.fill(9, 2, 3, 3, SILVER);
    glyph.line((10, 3), (11, 4), GRAY);
}

fn glyph_new_project() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g, WHITE);
    g.fill(5, 4, 6, 1, NAVY);
    g.fill(5, 6, 4, 1, SILVER);
    g.fill(11, 9, 4, 4, GREEN);
    g.fill(12, 8, 2, 6, GREEN);
    g.frame(11, 9, 4, 4, BLACK);
    g
}

fn glyph_new_file() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g, WHITE);
    g.fill(6, 6, 4, 1, SILVER);
    g.fill(6, 9, 4, 1, SILVER);
    g
}

fn glyph_open() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 4, 8, 3, BLACK);
    g.fill(2, 5, 6, 2, YELLOW);
    g.frame(3, 7, 11, 7, BLACK);
    g.fill(4, 8, 9, 5, YELLOW);
    g.line((4, 12), (12, 12), SILVER);
    g
}

fn glyph_save() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 12, 14, BLACK);
    g.fill(3, 2, 10, 13, NAVY);
    g.fill(5, 3, 5, 4, WHITE);
    g.fill(6, 8, 4, 7, SILVER);
    g.fill(8, 9, 1, 5, DARK);
    g
}

fn glyph_save_all() -> Glyph {
    let mut g = glyph_save();
    g.frame(0, 4, 4, 10, BLACK);
    g.fill(1, 5, 2, 8, SILVER);
    g
}

fn glyph_cut() -> Glyph {
    let mut g = Glyph::new();
    g.line((4, 2), (11, 11), DARK);
    g.line((11, 2), (4, 11), DARK);
    g.frame(2, 11, 3, 3, BLACK);
    g.frame(11, 11, 3, 3, BLACK);
    g.fill(4, 1, 2, 2, RED);
    g.fill(10, 1, 2, 2, RED);
    g
}

fn glyph_copy() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 9, 12, BLACK);
    g.fill(3, 2, 7, 10, WHITE);
    g.frame(5, 4, 9, 11, BLACK);
    g.fill(6, 5, 7, 9, WHITE);
    g.fill(7, 7, 5, 1, SILVER);
    g.fill(7, 9, 5, 1, SILVER);
    g
}

fn glyph_paste() -> Glyph {
    let mut g = Glyph::new();
    g.frame(4, 1, 8, 2, BLACK);
    g.fill(5, 2, 6, 1, SILVER);
    g.frame(2, 3, 12, 12, BLACK);
    g.fill(3, 4, 10, 10, WHITE);
    g.fill(5, 1, 6, 3, SILVER);
    g.frame(5, 1, 6, 3, BLACK);
    g.fill(5, 7, 6, 1, SILVER);
    g.fill(5, 10, 6, 1, SILVER);
    g
}

fn glyph_undo() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 8), (8, 3), NAVY);
    g.line((3, 8), (8, 13), NAVY);
    g.line((5, 8), (13, 8), NAVY);
    g.line((11, 8), (13, 10), NAVY);
    g.line((13, 8), (13, 12), NAVY);
    g.fill(7, 7, 6, 3, NAVY);
    g
}

fn glyph_redo() -> Glyph {
    let mut g = Glyph::new();
    g.line((13, 8), (8, 3), GREEN);
    g.line((13, 8), (8, 13), GREEN);
    g.line((11, 8), (3, 8), GREEN);
    g.line((5, 8), (3, 10), GREEN);
    g.line((3, 8), (3, 12), GREEN);
    g.fill(3, 7, 6, 3, GREEN);
    g
}

fn glyph_start() -> Glyph {
    let mut g = Glyph::new();
    g.play(4, 2, 12, GREEN);
    g.line((4, 2), (10, 8), DARK);
    g.line((10, 8), (4, 14), DARK);
    g
}

fn glyph_break() -> Glyph {
    let mut g = Glyph::new();
    g.frame(4, 3, 8, 11, BLACK);
    g.fill(5, 4, 6, 9, BLUE);
    g.fill(7, 6, 1, 5, WHITE);
    g.fill(9, 6, 1, 5, WHITE);
    g
}

fn glyph_stop() -> Glyph {
    let mut g = Glyph::new();
    g.frame(3, 3, 10, 10, BLACK);
    g.fill(4, 4, 8, 8, RED);
    g
}

fn glyph_build() -> Glyph {
    let mut g = Glyph::new();
    // A mallet head over a handle: build, not a product's hammer artwork.
    g.frame(3, 2, 10, 5, BLACK);
    g.fill(4, 3, 8, 3, YELLOW);
    g.fill(7, 7, 3, 7, DARK);
    g.frame(6, 12, 5, 3, BLACK);
    g.fill(7, 13, 3, 1, SILVER);
    g
}

fn glyph_build_selection() -> Glyph {
    let mut g = glyph_build();
    g.fill(1, 10, 4, 1, GREEN);
    g.fill(1, 12, 3, 1, GREEN);
    g
}

fn glyph_cancel_build() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 2, 2, 2, RED);
    g.fill(5, 5, 2, 2, RED);
    g.fill(8, 8, 2, 2, RED);
    g.fill(11, 11, 2, 2, RED);
    g.fill(11, 2, 2, 2, BLACK);
    g.fill(8, 5, 2, 2, BLACK);
    g.fill(5, 8, 2, 2, BLACK);
    g.fill(2, 11, 2, 2, BLACK);
    g
}

fn glyph_solution() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 2, 9, 8, BLACK);
    g.fill(3, 3, 7, 6, WHITE);
    g.fill(2, 2, 9, 2, NAVY);
    g.frame(5, 6, 9, 8, BLACK);
    g.fill(6, 7, 7, 6, WHITE);
    g.fill(5, 6, 9, 2, TEAL);
    g
}

fn glyph_project() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 11, 14, BLACK);
    g.fill(3, 2, 9, 12, WHITE);
    g.line((9, 1), (13, 5), BLACK);
    g.fill(9, 1, 4, 4, SILVER);
    g.fill(4, 6, 4, 1, NAVY);
    g.fill(4, 9, 6, 1, SILVER);
    g.fill(4, 12, 5, 1, SILVER);
    g
}

fn glyph_reference() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 3, 6, 10, BLACK);
    g.fill(2, 4, 4, 8, WHITE);
    g.frame(9, 3, 6, 10, BLACK);
    g.fill(10, 4, 4, 8, WHITE);
    g.line((6, 8), (10, 8), RED);
    g
}

fn glyph_cs() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g, WHITE);
    g.fill(5, 5, 5, 1, BLUE);
    g.fill(5, 9, 5, 1, BLUE);
    g.fill(5, 7, 1, 1, BLUE);
    g.fill(9, 7, 1, 1, BLUE);
    g.fill(5, 8, 5, 1, BLUE);
    g.line((11, 9), (14, 9), NAVY);
    g.line((12, 8), (12, 11), NAVY);
    g.line((13, 8), (13, 11), NAVY);
    g
}

fn glyph_form() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 10, WHITE);
    g.fill(2, 3, 12, 2, NAVY);
    g.fill(4, 7, 6, 1, SILVER);
    g.fill(4, 9, 4, 1, SILVER);
    g
}

fn glyph_class() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 12, 10, BLACK);
    g.fill(3, 2, 10, 8, WHITE);
    g.fill(2, 1, 12, 2, PURPLE);
    g.fill(1, 7, 3, 6, NAVY);
    g.fill(12, 7, 3, 6, NAVY);
    g.line((4, 13), (12, 13), NAVY);
    g
}

fn glyph_folder() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 4, 14, 10, BLACK);
    g.fill(2, 6, 12, 7, YELLOW);
    g.fill(2, 4, 6, 2, YELLOW);
    g.line((2, 4), (2, 3), BLACK);
    g.line((7, 4), (7, 3), BLACK);
    g.line((2, 3), (7, 3), BLACK);
    g
}

fn glyph_categorized() -> Glyph {
    let mut g = Glyph::new();
    for row in 0..3 {
        let y = 2 + row * 4;
        g.frame(3, y, 2, 2, BLACK);
        g.fill(6, y + 1, 8, 1, GRAY);
    }
    g.fill(3, 2, 1, 1, BLACK);
    g
}

fn glyph_alphabetic() -> Glyph {
    let mut g = Glyph::new();
    // A stacked A and Z, drawn from strokes so no letter font is involved.
    g.line((3, 7), (5, 2), BLACK);
    g.line((5, 2), (7, 7), BLACK);
    g.line((4, 5), (6, 5), BLACK);
    g.line((10, 14), (14, 14), BLACK);
    g.line((10, 14), (14, 9), BLACK);
    g.line((10, 9), (14, 9), BLACK);
    g
}

fn glyph_event() -> Glyph {
    let mut g = Glyph::new();
    g.line((9, 1), (4, 8), YELLOW);
    g.line((4, 8), (8, 8), YELLOW);
    g.line((8, 8), (6, 14), YELLOW);
    g.line((6, 14), (12, 6), YELLOW);
    g.line((12, 6), (8, 6), YELLOW);
    g.line((8, 6), (9, 1), YELLOW);
    g
}

fn glyph_properties() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 10, WHITE);
    g.fill(1, 2, 14, 2, NAVY);
    for row in 0..3 {
        g.fill(3, 6 + row * 3, 5, 1, GRAY);
        g.fill(9, 6 + row * 3, 4, 1, SILVER);
    }
    g.fill(8, 3, 1, 10, SILVER);
    g
}

fn glyph_toolbox() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 5, 14, 9, BLACK);
    g.fill(2, 6, 12, 7, SILVER);
    g.fill(5, 3, 6, 2, DARK);
    g.fill(5, 2, 6, 1, BLACK);
    g.line((4, 9), (11, 9), NAVY);
    g
}

fn glyph_server() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 12, 6, BLACK);
    g.fill(3, 2, 10, 4, SILVER);
    g.frame(2, 9, 12, 6, BLACK);
    g.fill(3, 10, 10, 4, SILVER);
    g.fill(11, 3, 2, 2, GREEN);
    g.fill(11, 11, 2, 2, GREEN);
    g
}

fn glyph_output() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 10, BLACK);
    g.fill(4, 5, 2, 1, GREEN);
    g.fill(7, 5, 5, 1, GREEN);
    g.fill(4, 8, 5, 1, GREEN);
    g.fill(4, 11, 2, 1, GREEN);
    g
}

fn glyph_task() -> Glyph {
    let mut g = Glyph::new();
    for row in 0..3 {
        let y = 2 + row * 4;
        g.frame(2, y, 4, 3, BLACK);
        g.fill(3, y + 1, 2, 1, WHITE);
        g.fill(8, y + 1, 6, 1, GRAY);
    }
    g.fill(3, 6, 2, 1, GREEN);
    g
}

fn glyph_find() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 2, 9, 9, BLACK);
    g.fill(3, 3, 7, 7, WHITE);
    g.line((10, 10), (14, 14), DARK);
    g.fill(9, 9, 2, 2, DARK);
    g
}

fn glyph_design() -> Glyph {
    let mut g = Glyph::new();
    g.line((2, 14), (10, 6), YELLOW);
    g.fill(9, 5, 3, 3, YELLOW);
    g.line((11, 3), (14, 6), SILVER);
    g.frame(2, 12, 4, 3, BLACK);
    g
}

fn glyph_code() -> Glyph {
    let mut g = Glyph::new();
    g.line((6, 3), (2, 8), BLUE);
    g.line((2, 8), (6, 13), BLUE);
    g.line((10, 3), (14, 8), BLUE);
    g.line((14, 8), (10, 13), BLUE);
    g.fill(8, 5, 1, 2, RED);
    g.fill(8, 10, 1, 2, RED);
    g
}

fn glyph_link() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 6, 6, 4, NAVY);
    g.frame(9, 6, 6, 4, NAVY);
    g.fill(5, 7, 6, 2, BLUE);
    g
}

/// An original 16×16 stopwatch: a stem, a round face and two hands. Used for a non-visual
/// timer component so it reads as a clock rather than a help or question mark.
/// A menu bar: a framed strip with three caption blocks, and one open drop panel.
fn glyph_menu() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 3, SILVER);
    g.frame(0, 1, 16, 4, BLACK);
    g.fill(2, 2, 3, 1, NAVY);
    g.fill(6, 2, 3, 1, DARK);
    g.fill(10, 2, 3, 1, DARK);
    g.fill(2, 5, 8, 1, BLACK);
    g.fill(2, 6, 8, 1, WHITE);
    g.fill(3, 6, 5, 1, SILVER);
    g.fill(2, 7, 8, 6, WHITE);
    g.frame(1, 5, 10, 8, BLACK);
    g.fill(3, 7, 6, 1, NAVY);
    g.fill(3, 9, 4, 1, SILVER);
    g.fill(3, 11, 5, 1, SILVER);
    g
}

fn glyph_timer() -> Glyph {
    let mut g = Glyph::new();
    // Stem.
    g.fill(6, 0, 4, 1, BLACK);
    g.fill(7, 0, 2, 1, SILVER);
    g.fill(7, 1, 2, 1, BLACK);
    g.fill(7, 2, 2, 1, SILVER);
    // Bezel.
    g.fill(5, 3, 6, 1, BLACK);
    g.fill(4, 4, 8, 1, BLACK);
    g.fill(3, 5, 1, 6, BLACK);
    g.fill(12, 5, 1, 6, BLACK);
    g.fill(4, 11, 8, 1, BLACK);
    g.fill(5, 12, 6, 1, BLACK);
    // Face.
    g.fill(5, 4, 6, 1, WHITE);
    g.fill(4, 5, 8, 6, WHITE);
    g.fill(5, 11, 6, 1, WHITE);
    // Hands: minute to 12, hour to 3.
    g.fill(8, 5, 1, 4, NAVY);
    g.fill(8, 9, 3, 1, NAVY);
    g.set(8, 9, RED);
    // Pushers.
    g.fill(1, 6, 2, 2, SILVER);
    g.frame(1, 6, 2, 2, BLACK);
    g.fill(13, 6, 2, 2, SILVER);
    g.frame(13, 6, 2, 2, BLACK);
    g
}

fn glyph_help() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 1, 12, 14, BLACK);
    g.fill(3, 2, 10, 12, YELLOW);
    g.line((6, 5), (9, 5), NAVY);
    g.line((9, 5), (9, 7), NAVY);
    g.line((9, 7), (7, 8), NAVY);
    g.fill(7, 10, 2, 2, NAVY);
    g
}

/// Indices of the 32×32 New Project template glyphs.
pub mod template {
    pub const WINDOWS_APP: usize = 0;
    pub const CLASS_LIBRARY: usize = 1;
    pub const CONSOLE: usize = 2;
    pub const EMPTY: usize = 3;
    pub const CONTROL_LIBRARY: usize = 4;
    pub const WEB_APP: usize = 5;
    pub const SERVICE: usize = 6;
    pub const SETUP: usize = 7;
}

/// A 32×32 original template glyph.
struct BigGlyph {
    pixels: [Color; 32 * 32],
}

impl BigGlyph {
    fn new() -> Self {
        Self {
            pixels: [CLEAR; 32 * 32],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if (0..32).contains(&x) && (0..32).contains(&y) {
            self.pixels[(y * 32 + x) as usize] = color;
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
        let (mut x0, mut y0) = from;
        let (x1, y1) = to;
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
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for pixel in &self.pixels {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        Image::from_rgba(32, 32, rgba).expect("32×32 RGBA is a valid image")
    }

    fn image16(&self) -> Image {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16 {
            for x in 0..16 {
                let mut sum = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let pixel = self.pixels[((y * 2 + dy) * 32 + x * 2 + dx) as usize];
                    for (channel, value) in sum.iter_mut().zip([pixel.r, pixel.g, pixel.b, pixel.a])
                    {
                        *channel += u32::from(value);
                    }
                }
                for channel in sum {
                    rgba.push((channel / 4) as u8);
                }
            }
        }
        Image::from_rgba(16, 16, rgba).expect("16×16 RGBA is a valid image")
    }
}

/// The 32×32 template icons and their 16×16 versions for the small-icon toggle.
pub fn template_images() -> (ImageList, ImageList) {
    let builders: [fn() -> BigGlyph; 8] = [
        template_windows_app,
        template_class_library,
        template_console,
        template_empty,
        template_control_library,
        template_web_app,
        template_service,
        template_setup,
    ];
    let glyphs: Vec<BigGlyph> = builders.into_iter().map(|build| build()).collect();
    let mut large = ImageList::new(32, 32);
    let mut small = ImageList::new(16, 16);
    for glyph in &glyphs {
        large.add(&glyph.image());
        small.add(&glyph.image16());
    }
    (large, small)
}

fn window_glyph(g: &mut BigGlyph, x: i32, y: i32, w: i32, h: i32, title: Color) {
    g.fill(x, y, w, h, SILVER);
    g.frame(x, y, w, h, BLACK);
    g.fill(x + 1, y + 1, w - 2, 5, title);
    g.fill(x + 1, y + 6, w - 2, h - 7, WHITE);
}

fn template_windows_app() -> BigGlyph {
    let mut g = BigGlyph::new();
    window_glyph(&mut g, 3, 5, 26, 21, NAVY);
    g.fill(7, 15, 10, 3, SILVER);
    g.frame(7, 15, 10, 3, BLACK);
    g.fill(7, 21, 18, 3, SILVER);
    g.frame(7, 21, 18, 3, BLACK);
    g.fill(2, 2, 5, 5, BLUE);
    g.frame(2, 2, 5, 5, BLACK);
    g
}

fn template_class_library() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(7, 3, 18, 26, WHITE);
    g.frame(7, 3, 18, 26, BLACK);
    g.fill(10, 8, 12, 2, NAVY);
    g.fill(10, 13, 8, 1, GRAY);
    g.fill(10, 16, 10, 1, GRAY);
    g.fill(10, 19, 7, 1, GRAY);
    g.fill(4, 10, 4, 4, SILVER);
    g.frame(4, 10, 4, 4, BLACK);
    g.fill(24, 20, 4, 4, SILVER);
    g.frame(24, 20, 4, 4, BLACK);
    g
}

fn template_console() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(3, 7, 26, 20, BLACK);
    g.frame(3, 7, 26, 20, GRAY);
    g.fill(7, 12, 3, 3, GREEN);
    g.fill(11, 13, 8, 1, GREEN);
    g.fill(7, 19, 10, 1, SILVER);
    g
}

fn template_empty() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(6, 5, 20, 24, WHITE);
    g.frame(6, 5, 20, 24, BLACK);
    for x in (8..25).step_by(3) {
        g.fill(x, 8, 1, 1, GRAY);
        g.fill(x, 26, 1, 1, GRAY);
    }
    for y in (8..27).step_by(3) {
        g.fill(8, y, 1, 1, GRAY);
        g.fill(24, y, 1, 1, GRAY);
    }
    g
}

fn template_control_library() -> BigGlyph {
    let mut g = BigGlyph::new();
    window_glyph(&mut g, 3, 5, 26, 21, TEAL);
    g.fill(7, 15, 18, 3, SILVER);
    g.frame(7, 15, 18, 3, BLACK);
    g.fill(15, 13, 3, 7, NAVY);
    g.frame(14, 12, 5, 9, BLACK);
    g.fill(7, 21, 8, 3, WHITE);
    g.frame(7, 21, 8, 3, GRAY);
    g
}

fn template_web_app() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(8, 4, 20, 24, WHITE);
    g.frame(8, 4, 20, 24, BLACK);
    g.fill(11, 8, 14, 2, NAVY);
    g.frame(14, 13, 12, 12, BLUE);
    g.fill(15, 14, 10, 10, WHITE);
    g.frame(19, 13, 2, 12, BLUE);
    g.frame(14, 18, 12, 2, BLUE);
    g
}

fn template_service() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(10, 10, 12, 12, SILVER);
    g.frame(10, 10, 12, 12, BLACK);
    for (x, y, w, h) in [(12, 4, 8, 6), (12, 22, 8, 6), (4, 12, 6, 8), (22, 12, 6, 8)] {
        g.fill(x, y, w, h, SILVER);
        g.frame(x, y, w, h, BLACK);
    }
    g.fill(14, 14, 4, 4, NAVY);
    g
}

fn template_setup() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(4, 9, 24, 18, Color::rgb(0xc08040));
    g.frame(4, 9, 24, 18, BLACK);
    g.fill(4, 9, 24, 4, Color::rgb(0xe0b060));
    g.fill(14, 9, 4, 18, SILVER);
    g.frame(14, 9, 4, 18, GRAY);
    g.line((8, 15), (12, 19), WHITE);
    g.line((12, 19), (8, 23), WHITE);
    g
}

fn glyph_view_large() -> Glyph {
    let mut g = Glyph::new();
    for (x, y) in [(2, 2), (9, 2), (2, 9), (9, 9)] {
        g.fill(x, y, 5, 5, NAVY);
        g.frame(x, y, 5, 5, BLACK);
    }
    g
}

fn glyph_view_small() -> Glyph {
    let mut g = Glyph::new();
    for y in [3, 7, 11] {
        g.fill(2, y, 3, 2, NAVY);
        g.frame(2, y, 3, 2, BLACK);
        g.fill(7, y, 7, 1, GRAY);
    }
    g
}

/// Step Into: a down arrow entering a bracket.
fn glyph_step_into() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 8), (3, 13), DARK);
    g.line((3, 13), (12, 13), DARK);
    g.line((12, 13), (12, 8), DARK);
    g.fill(7, 1, 2, 7, GREEN);
    g.line((5, 7), (7, 10), GREEN);
    g.line((9, 7), (7, 10), GREEN);
    g
}

/// Step Over: an arrow arching over a bracket.
fn glyph_step_over() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 13), (3, 9), DARK);
    g.line((3, 13), (12, 13), DARK);
    g.line((12, 13), (12, 9), DARK);
    g.line((2, 10), (3, 6), GREEN);
    g.line((3, 6), (12, 6), GREEN);
    g.line((12, 6), (13, 10), GREEN);
    g.line((10, 8), (13, 10), GREEN);
    g.line((11, 12), (13, 10), GREEN);
    g
}

/// Step Out: an arrow leaving a bracket upwards.
fn glyph_step_out() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 3), (3, 8), DARK);
    g.line((3, 8), (12, 8), DARK);
    g.line((12, 8), (12, 3), DARK);
    g.fill(7, 8, 2, 7, GREEN);
    g.line((5, 6), (7, 3), GREEN);
    g.line((9, 6), (7, 3), GREEN);
    g
}

/// Show Next Statement: a yellow arrow.
fn glyph_next_statement() -> Glyph {
    let mut g = Glyph::new();
    g.play(3, 3, 10, YELLOW);
    g.line((3, 2), (11, 8), DARK);
    g.line((11, 8), (3, 14), DARK);
    g
}

/// Restart: an open circular arrow.
fn glyph_restart() -> Glyph {
    let mut g = Glyph::new();
    let points = [
        (11, 3),
        (7, 2),
        (4, 3),
        (2, 6),
        (2, 9),
        (4, 12),
        (7, 13),
        (10, 12),
        (12, 9),
    ];
    for pair in points.windows(2) {
        g.line(pair[0], pair[1], GREEN);
    }
    g.line((8, 1), (11, 3), GREEN);
    g.line((11, 6), (11, 3), GREEN);
    g
}

/// Break All: the pause bars.
fn glyph_break_all() -> Glyph {
    let mut g = Glyph::new();
    for x in [4, 9] {
        g.frame(x, 3, 4, 11, BLACK);
        g.fill(x + 1, 4, 2, 9, BLUE);
    }
    g
}

/// An open book: two white pages either side of a dark spine.
fn glyph_book() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 3, 14, 10, DARK);
    g.fill(2, 4, 12, 8, WHITE);
    g.fill(7, 3, 2, 11, NAVY);
    for row in [6, 8, 10] {
        g.fill(3, row, 3, 1, SILVER);
        g.fill(10, row, 3, 1, SILVER);
    }
    g
}

/// An index: bullet boxes beside three text rows.
fn glyph_index_list() -> Glyph {
    let mut g = Glyph::new();
    for row in [2, 7, 12] {
        g.fill(1, row, 2, 2, NAVY);
        g.fill(5, row, 10, 1, BLACK);
        g.fill(5, row + 2, 7, 1, SILVER);
    }
    g
}

/// A magnifier: a round lens with a short handle.
fn glyph_search() -> Glyph {
    let mut g = Glyph::new();
    for y in 1..11 {
        for x in 1..11 {
            let dx = x - 5;
            let dy = y - 5;
            let d2 = dx * dx + dy * dy;
            if (12..=20).contains(&d2) {
                g.set(x, y, NAVY);
            } else if d2 < 12 {
                g.set(x, y, WHITE);
            }
        }
    }
    g.line((9, 9), (14, 14), DARK);
    g.line((10, 9), (15, 14), DARK);
    g
}

/// A left arrow with a stop bar: the topic history's Back command.
fn glyph_back() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 3, 2, 10, NAVY);
    g.play(12, 3, 10, GREEN);
    g.line((12, 3), (5, 8), DARK);
    g.line((5, 8), (12, 13), DARK);
    g
}

/// A right arrow with a stop bar: the topic history's Forward command.
fn glyph_forward() -> Glyph {
    let mut g = Glyph::new();
    g.fill(12, 3, 2, 10, NAVY);
    g.play(2, 3, 10, GREEN);
    g.line((3, 3), (10, 8), DARK);
    g.line((10, 8), (3, 13), DARK);
    g
}
