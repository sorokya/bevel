//! Original 16×16 stand-in glyphs for the toolbars and trees, drawn from primitives in code.
//!
//! No icon, logo or splash art is copied from any product: these are deliberately plain
//! symbols (a page, a folder, a triangle, a box) that only have to read at a glance in a
//! 16 px toolbar slot.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`]. Components and project nodes reuse glyphs where a generic
/// stand-in is enough.
pub mod icon {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const SAVE_ALL: usize = 3;
    pub const CUT: usize = 4;
    pub const COPY: usize = 5;
    pub const PASTE: usize = 6;
    pub const UNDO: usize = 7;
    pub const REDO: usize = 8;
    pub const RUN: usize = 9;
    pub const PAUSE: usize = 10;
    pub const STEP: usize = 11;
    pub const STOP: usize = 12;
    pub const FORM: usize = 13;
    pub const UNIT: usize = 14;
    pub const OBJECT: usize = 15;
    pub const HELP: usize = 16;
    pub const POINTER: usize = 17;
    pub const BUTTON: usize = 18;
    pub const LABEL: usize = 19;
    pub const EDIT: usize = 20;
    pub const MEMO: usize = 21;
    pub const CHECK: usize = 22;
    pub const RADIO: usize = 23;
    pub const GROUP: usize = 24;
    pub const PANEL: usize = 25;
    pub const IMAGE: usize = 26;
    pub const MENU: usize = 27;
    pub const POPUP: usize = 28;
    pub const PAGE: usize = 29;
    pub const LIST: usize = 30;
    pub const TREE: usize = 31;
    pub const SCROLL: usize = 32;
    pub const SPLITTER: usize = 33;
    pub const PROGRESS: usize = 34;
    pub const TRACK: usize = 35;
    pub const COMBO: usize = 36;
    pub const FOLDER: usize = 37;
    pub const CPP: usize = 38;
    pub const HEADER: usize = 39;
    pub const CLASS: usize = 40;
    pub const TIMER: usize = 41;
    pub const IMAGELIST: usize = 42;
    pub const ACTIONLIST: usize = 43;
    /// The first of the eighteen member glyphs (six kinds × three access overlays), in
    /// kind-major order: class, method, field, property, event, namespace.
    pub const MEMBER_BASE: usize = 44;
    /// The Data Access and Data Controls palette glyphs and the ten navigator buttons. They
    /// follow the eighteen member glyphs, so `MEMBER_BASE` stays put.
    pub const DATA_SOURCE: usize = 62;
    pub const DATA_TABLE: usize = 63;
    pub const DATA_QUERY: usize = 64;
    pub const DBGRID: usize = 65;
    pub const NAVIGATOR: usize = 66;
    pub const DBEDIT: usize = 67;
    pub const DBTEXT: usize = 68;
    pub const NAV_FIRST: usize = 69;
    pub const NAV_PRIOR: usize = 70;
    pub const NAV_NEXT: usize = 71;
    pub const NAV_LAST: usize = 72;
    pub const NAV_INSERT: usize = 73;
    pub const NAV_DELETE: usize = 74;
    pub const NAV_EDIT: usize = 75;
    pub const NAV_POST: usize = 76;
    pub const NAV_CANCEL: usize = 77;
    pub const NAV_REFRESH: usize = 78;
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

/// The image list every toolbar and tree uses.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for glyph in glyphs() {
        list.add(&glyph);
    }
    list
}

fn glyphs() -> Vec<Image> {
    let builders: [fn() -> Glyph; 44] = [
        glyph_new,
        glyph_open,
        glyph_save,
        glyph_save_all,
        glyph_cut,
        glyph_copy,
        glyph_paste,
        glyph_undo,
        glyph_redo,
        glyph_run,
        glyph_pause,
        glyph_step,
        glyph_stop,
        glyph_form,
        glyph_unit,
        glyph_object,
        glyph_help,
        glyph_pointer,
        glyph_button,
        glyph_label,
        glyph_edit,
        glyph_memo,
        glyph_check,
        glyph_radio,
        glyph_group,
        glyph_panel,
        glyph_image,
        glyph_menu,
        glyph_popup,
        glyph_page,
        glyph_list,
        glyph_tree,
        glyph_scroll,
        glyph_splitter,
        glyph_progress,
        glyph_track,
        glyph_combo,
        glyph_folder,
        glyph_cpp,
        glyph_header,
        glyph_class,
        glyph_timer,
        glyph_image_list,
        glyph_action_list,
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
    for build in [
        glyph_data_source as fn() -> Glyph,
        glyph_data_table,
        glyph_data_query,
        glyph_dbgrid,
        glyph_navigator,
        glyph_dbedit,
        glyph_dbtext,
        glyph_nav_first,
        glyph_nav_prior,
        glyph_nav_next,
        glyph_nav_last,
        glyph_nav_insert,
        glyph_nav_delete,
        glyph_nav_edit,
        glyph_nav_post,
        glyph_nav_cancel,
        glyph_nav_refresh,
    ] {
        images.push(build().image());
    }
    images
}

/// A database cylinder with a small link arrow: `TDataSource`.
fn glyph_data_source() -> Glyph {
    let mut g = Glyph::new();
    // Cylinder body and its two ellipse bands.
    g.fill(3, 3, 8, 8, WHITE);
    g.frame(3, 2, 8, 10, NAVY);
    g.fill(3, 2, 8, 1, NAVY);
    g.fill(4, 3, 6, 1, NAVY);
    g.fill(4, 6, 6, 1, NAVY);
    g.fill(4, 9, 6, 1, NAVY);
    // The link arrow to the right.
    g.line((10, 6), (14, 6), GREEN);
    g.line((12, 4), (14, 6), GREEN);
    g.line((12, 8), (14, 6), GREEN);
    g
}

/// A table with a header band and two data rows: `TTable`.
fn glyph_data_table() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, WHITE);
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 3, NAVY);
    g.fill(2, 6, 12, 1, BLACK);
    g.fill(2, 9, 12, 1, SILVER);
    g.fill(2, 12, 12, 1, SILVER);
    for x in [5, 9, 13] {
        g.fill(x, 3, 1, 11, BLACK);
    }
    g.fill(3, 7, 2, 1, GRAY);
    g.fill(7, 7, 2, 1, GRAY);
    g.fill(10, 10, 2, 1, GRAY);
    g
}

/// A table with a magnifier: `TQuery`.
fn glyph_data_query() -> Glyph {
    let mut g = glyph_data_table();
    // Clear the lower-right corner for the lens.
    g.fill(8, 7, 7, 8, CLEAR);
    g.frame(7, 7, 7, 7, RED);
    g.fill(8, 8, 5, 5, WHITE);
    g.line((13, 13), (15, 15), RED);
    g
}

/// A data grid: header, indicator strip and three cells.
fn glyph_dbgrid() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, WHITE);
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(1, 2, 14, 3, SILVER);
    g.fill(1, 5, 14, 1, BLACK);
    g.fill(4, 2, 1, 12, BLACK);
    g.fill(8, 2, 1, 12, BLACK);
    g.fill(12, 2, 1, 12, BLACK);
    g.fill(2, 8, 2, 1, GRAY);
    g.fill(5, 11, 3, 1, GRAY);
    g.fill(9, 8, 3, 1, GRAY);
    g.fill(13, 11, 2, 1, GRAY);
    // The current-row marker in the indicator column.
    g.play(2, 7, 4, GREEN);
    g
}

/// A navigator strip: ten tiny buttons in a raised frame.
fn glyph_navigator() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 14, 8, SILVER);
    g.frame(1, 4, 14, 8, BLACK);
    for x in (3..14).step_by(2) {
        g.fill(x, 5, 1, 6, GRAY);
    }
    g.play(2, 6, 4, NAVY);
    g
}

/// A single-line edit box with a caret: `TDBEdit`.
fn glyph_dbedit() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 14, 8, WHITE);
    g.frame(1, 4, 14, 8, BLACK);
    g.fill(4, 6, 1, 4, BLACK);
    g.fill(6, 6, 5, 1, NAVY);
    g.fill(6, 9, 3, 1, GRAY);
    g
}

/// A text label with a data link dot: `TDBText`.
fn glyph_dbtext() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 3, 5, 1, NAVY);
    g.fill(1, 6, 9, 1, BLACK);
    g.fill(1, 9, 7, 1, BLACK);
    g.fill(1, 12, 8, 1, BLACK);
    g.fill(11, 9, 4, 4, GREEN);
    g
}

fn glyph_nav_first() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 4, 2, 8, NAVY);
    g.fill(5, 4, 1, 8, NAVY);
    g.play(7, 4, 8, NAVY);
    g.play(11, 4, 8, NAVY);
    g
}

fn glyph_nav_prior() -> Glyph {
    let mut g = Glyph::new();
    g.play(4, 4, 8, NAVY);
    g.play(9, 4, 8, NAVY);
    g
}

fn glyph_nav_next() -> Glyph {
    let mut g = Glyph::new();
    // Mirror the renderer's left-pointing triangle: draw rows from the right.
    for row in 0..8i32 {
        let inset = (row - 4).abs();
        let width = (4 - inset).max(0) + 1;
        g.fill(11 - width, 4 + row, width, 1, NAVY);
        g.fill(6 - width, 4 + row, width, 1, NAVY);
    }
    g
}

fn glyph_nav_last() -> Glyph {
    let mut g = Glyph::new();
    g.play(3, 4, 8, NAVY);
    g.play(7, 4, 8, NAVY);
    g.fill(11, 4, 2, 8, NAVY);
    g.fill(14, 4, 1, 8, NAVY);
    g
}

fn glyph_nav_insert() -> Glyph {
    let mut g = Glyph::new();
    g.fill(7, 2, 2, 12, GREEN);
    g.fill(2, 7, 12, 2, GREEN);
    g
}

fn glyph_nav_delete() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 3), (12, 12), RED);
    g.line((12, 3), (3, 12), RED);
    g.line((4, 3), (13, 12), RED);
    g.line((11, 3), (2, 12), RED);
    g
}

fn glyph_nav_edit() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 13), (11, 5), NAVY);
    g.line((4, 13), (12, 5), NAVY);
    g.fill(11, 3, 2, 2, YELLOW);
    g.fill(2, 13, 3, 2, BLACK);
    g
}

fn glyph_nav_post() -> Glyph {
    let mut g = Glyph::new();
    g.line((2, 8), (6, 12), GREEN);
    g.line((3, 8), (6, 11), GREEN);
    g.line((6, 12), (13, 4), GREEN);
    g.line((7, 12), (13, 5), GREEN);
    g
}

fn glyph_nav_cancel() -> Glyph {
    let mut g = Glyph::new();
    g.line((4, 4), (11, 11), RED);
    g.line((11, 4), (4, 11), RED);
    g
}

fn glyph_nav_refresh() -> Glyph {
    let mut g = Glyph::new();
    // Two arcs with arrowheads, drawn from short line segments.
    for (x, y) in [(4, 4), (5, 3), (6, 2), (7, 2), (8, 3), (9, 4)] {
        g.set(x, y, TEAL);
    }
    for (x, y) in [(11, 4), (12, 5), (12, 6), (11, 7), (10, 8), (9, 9)] {
        g.set(x, y, TEAL);
    }
    for (x, y) in [(4, 11), (5, 12), (6, 13), (7, 13), (8, 12), (9, 11)] {
        g.set(x, y, TEAL);
    }
    for (x, y) in [(3, 10), (3, 9), (2, 8), (2, 7), (3, 6), (4, 5)] {
        g.set(x, y, TEAL);
    }
    g.line((10, 2), (12, 3), TEAL);
    g.line((10, 2), (11, 5), TEAL);
    g.line((5, 13), (3, 12), TEAL);
    g.line((5, 13), (4, 10), TEAL);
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
            g.fill(2, 3, 11, 2, NAVY);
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
            // A yellow key sticking out to the right.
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
    // The access badge sits over a white backing so it reads on every base.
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

fn page(glyph: &mut Glyph) {
    glyph.frame(3, 1, 10, 14, BLACK);
    glyph.fill(4, 2, 8, 12, WHITE);
    // The folded corner.
    glyph.fill(9, 1, 4, 4, WHITE);
    glyph.line((9, 1), (12, 4), BLACK);
    glyph.fill(9, 1, 1, 4, BLACK);
    glyph.fill(12, 3, 1, 2, BLACK);
}

fn glyph_new() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g);
    g.fill(5, 6, 6, 1, GRAY);
    g.fill(5, 8, 5, 1, GRAY);
    // A green plus in the lower-right corner.
    g.fill(11, 8, 3, 7, GREEN);
    g.fill(9, 10, 7, 3, GREEN);
    g
}

fn glyph_open() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 5, 14, 9, YELLOW);
    g.frame(1, 5, 14, 9, BLACK);
    g.fill(1, 3, 6, 3, YELLOW);
    g.frame(1, 3, 6, 3, BLACK);
    // An open white front.
    g.fill(3, 8, 11, 5, WHITE);
    g.frame(3, 8, 11, 5, BLACK);
    g.line((2, 7), (14, 7), BLACK);
    g
}

fn glyph_save() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 1, 14, 14, NAVY);
    g.frame(1, 1, 14, 14, BLACK);
    g.fill(4, 2, 8, 5, WHITE);
    g.fill(5, 3, 6, 1, GRAY);
    g.fill(5, 5, 6, 1, GRAY);
    g.fill(4, 9, 8, 5, SILVER);
    g.frame(4, 9, 8, 5, BLACK);
    g.fill(6, 10, 4, 3, DARK);
    g
}

fn glyph_save_all() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 10, 11, NAVY);
    g.frame(1, 4, 10, 11, BLACK);
    g.fill(3, 5, 5, 4, WHITE);
    g.fill(3, 11, 6, 2, SILVER);
    g.fill(6, 1, 9, 12, NAVY);
    g.frame(6, 1, 9, 12, BLACK);
    g.fill(8, 2, 5, 4, WHITE);
    g.fill(8, 9, 5, 2, SILVER);
    g
}

fn glyph_cut() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 3), (11, 11), BLACK);
    g.line((12, 3), (5, 10), GRAY);
    g.frame(2, 11, 4, 4, RED);
    g.fill(3, 12, 2, 2, WHITE);
    g.frame(10, 11, 4, 4, RED);
    g.fill(11, 12, 2, 2, WHITE);
    g
}

fn glyph_copy() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 1, 9, 10, BLACK);
    g.fill(2, 2, 7, 8, WHITE);
    g.fill(3, 4, 5, 1, GRAY);
    g.fill(3, 6, 4, 1, GRAY);
    g.frame(5, 5, 10, 10, BLACK);
    g.fill(6, 6, 8, 8, WHITE);
    g.fill(7, 8, 6, 1, GRAY);
    g.fill(7, 10, 5, 1, GRAY);
    g
}

fn glyph_paste() -> Glyph {
    let mut g = Glyph::new();
    g.fill(5, 1, 6, 2, SILVER);
    g.frame(4, 2, 8, 4, BLACK);
    g.frame(2, 3, 12, 12, BLACK);
    g.fill(3, 4, 10, 10, WHITE);
    g.fill(5, 7, 6, 1, NAVY);
    g.fill(5, 9, 6, 1, GRAY);
    g.fill(5, 11, 4, 1, GRAY);
    g
}

fn glyph_undo() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 5), (12, 5), BLACK);
    g.line((12, 5), (12, 10), BLACK);
    g.line((12, 10), (8, 10), BLACK);
    g.line((3, 5), (6, 2), BLACK);
    g.line((3, 5), (6, 8), BLACK);
    g.fill(7, 10, 2, 1, BLACK);
    g
}

fn glyph_redo() -> Glyph {
    let mut g = Glyph::new();
    g.line((3, 5), (12, 5), BLACK);
    g.line((3, 5), (3, 10), BLACK);
    g.line((3, 10), (7, 10), BLACK);
    g.line((12, 5), (9, 2), BLACK);
    g.line((12, 5), (9, 8), BLACK);
    g.fill(7, 10, 2, 1, BLACK);
    g
}

fn glyph_run() -> Glyph {
    let mut g = Glyph::new();
    g.play(3, 2, 12, GREEN);
    g.line((3, 2), (3, 13), BLACK);
    g
}

fn glyph_pause() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 2, 4, 12, NAVY);
    g.fill(9, 2, 4, 12, NAVY);
    g.frame(2, 1, 6, 14, BLACK);
    g.frame(8, 1, 6, 14, BLACK);
    g
}

fn glyph_step() -> Glyph {
    let mut g = Glyph::new();
    g.play(2, 2, 12, GREEN);
    g.line((2, 2), (2, 13), BLACK);
    g.fill(9, 2, 3, 12, NAVY);
    g.frame(8, 1, 5, 14, BLACK);
    g
}

fn glyph_stop() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 3, 10, 10, RED);
    g.frame(2, 2, 12, 12, BLACK);
    g.fill(4, 4, 2, 2, WHITE);
    g
}

fn glyph_form() -> Glyph {
    let mut g = Glyph::new();
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 3, NAVY);
    g.fill(2, 6, 12, 7, WHITE);
    g.fill(12, 3, 2, 2, SILVER);
    g.fill(2, 10, 12, 1, GRAY);
    g
}

fn glyph_unit() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g);
    g.fill(5, 5, 3, 1, NAVY);
    g.fill(8, 5, 3, 1, GREEN);
    g.fill(5, 7, 6, 1, GRAY);
    g.fill(5, 9, 2, 1, NAVY);
    g.fill(7, 9, 5, 1, GRAY);
    g.fill(5, 11, 6, 1, GRAY);
    g
}

fn glyph_object() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 2, 12, 12, GRAY);
    g.frame(5, 5, 6, 6, BLACK);
    g.fill(6, 6, 4, 4, NAVY);
    g.fill(8, 0, 1, 5, GRAY);
    g.fill(8, 11, 1, 5, GRAY);
    g.fill(0, 8, 5, 1, GRAY);
    g.fill(11, 8, 5, 1, GRAY);
    g
}

/// An original 16×16 stopwatch: a stem, a round face and two hands. Used for a non-visual
/// timer component so it reads as a clock rather than a help or question mark.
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

/// An original 16×16 image-list glyph: a stack of two framed pictures with a sun and a
/// horizon, the VCL `TImageList` shape without copying any product art.
fn glyph_image_list() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 1, 11, 9, SILVER);
    g.frame(3, 1, 11, 9, BLACK);
    g.fill(1, 5, 11, 9, Color::rgb(0xa0c8f0));
    g.frame(1, 5, 11, 9, BLACK);
    g.fill(3, 7, 2, 2, YELLOW);
    g.line((2, 12), (6, 8), GREEN);
    g.line((6, 8), (10, 12), GREEN);
    g.fill(8, 11, 3, 2, TEAL);
    g
}

/// An original 16×16 action-list glyph: a clipboard with a yellow event bolt, matching the
/// outline's event symbol.
fn glyph_action_list() -> Glyph {
    let mut g = Glyph::new();
    g.fill(3, 2, 10, 13, WHITE);
    g.frame(3, 2, 10, 13, BLACK);
    g.fill(5, 1, 6, 2, SILVER);
    g.frame(5, 1, 6, 2, BLACK);
    g.fill(5, 5, 6, 1, GRAY);
    g.fill(5, 7, 4, 1, GRAY);
    g.fill(5, 9, 5, 1, GRAY);
    g.line((11, 4), (7, 9), YELLOW);
    g.line((7, 9), (10, 9), YELLOW);
    g.line((10, 9), (8, 14), YELLOW);
    g.line((8, 14), (13, 8), YELLOW);
    g.line((13, 8), (10, 8), YELLOW);
    g.line((10, 8), (11, 4), YELLOW);
    g
}

fn glyph_help() -> Glyph {
    let mut g = Glyph::new();
    g.frame(2, 2, 12, 12, NAVY);
    g.fill(3, 3, 10, 10, WHITE);
    g.fill(6, 4, 4, 2, NAVY);
    g.fill(9, 5, 2, 4, NAVY);
    g.fill(7, 8, 3, 2, NAVY);
    g.fill(7, 11, 2, 2, NAVY);
    g
}

fn glyph_pointer() -> Glyph {
    let mut g = Glyph::new();
    for row in 0..11 {
        let width = (row + 1).min(5);
        g.fill(3, 2 + row, width, 1, BLACK);
    }
    g.fill(3, 12, 3, 1, BLACK);
    g.fill(6, 9, 4, 2, BLACK);
    g.fill(8, 11, 3, 2, BLACK);
    g
}

fn glyph_button() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 14, 8, SILVER);
    g.frame(1, 4, 14, 8, BLACK);
    g.fill(2, 5, 12, 1, WHITE);
    g.fill(2, 5, 1, 6, WHITE);
    g.fill(2, 10, 12, 1, GRAY);
    g.fill(13, 5, 1, 6, GRAY);
    g
}

fn glyph_label() -> Glyph {
    let mut g = Glyph::new();
    g.line((4, 12), (7, 3), BLACK);
    g.line((7, 3), (10, 12), BLACK);
    g.fill(5, 8, 4, 2, BLACK);
    g
}

fn glyph_edit() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 14, 8, WHITE);
    g.frame(1, 4, 14, 8, BLACK);
    g.fill(2, 5, 12, 1, GRAY);
    g.fill(2, 5, 1, 6, GRAY);
    g.fill(4, 6, 1, 4, BLACK);
    g
}

fn glyph_memo() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g);
    g.fill(5, 5, 6, 1, GRAY);
    g.fill(5, 7, 5, 1, GRAY);
    g.fill(5, 9, 6, 1, GRAY);
    g.fill(5, 11, 4, 1, GRAY);
    g
}

fn glyph_check() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 2, 12, 12, SILVER);
    g.frame(2, 2, 12, 12, BLACK);
    g.fill(3, 3, 10, 1, WHITE);
    g.fill(3, 3, 1, 10, WHITE);
    g.fill(4, 4, 8, 8, WHITE);
    g.frame(4, 4, 8, 8, GRAY);
    g.line((5, 8), (7, 11), GREEN);
    g.line((7, 11), (11, 5), GREEN);
    g.line((5, 9), (7, 12), GREEN);
    g
}

fn glyph_radio() -> Glyph {
    let mut g = Glyph::new();
    g.frame(3, 3, 10, 10, BLACK);
    g.fill(4, 3, 8, 1, BLACK);
    g.fill(3, 4, 1, 8, BLACK);
    g.fill(4, 12, 8, 1, BLACK);
    g.fill(12, 4, 1, 8, BLACK);
    g.fill(4, 4, 8, 8, WHITE);
    g.fill(6, 6, 4, 4, BLACK);
    g
}

fn glyph_group() -> Glyph {
    let mut g = Glyph::new();
    // A dashed group-box outline.
    for x in (2..14).step_by(4) {
        g.fill(x, 3, 2, 1, GRAY);
        g.fill(x, 12, 2, 1, GRAY);
    }
    for y in (5..12).step_by(4) {
        g.fill(2, y, 1, 2, GRAY);
        g.fill(13, y, 1, 2, GRAY);
    }
    g.fill(5, 1, 6, 3, SILVER);
    g.frame(5, 1, 6, 3, GRAY);
    g
}

fn glyph_panel() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, SILVER);
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 1, WHITE);
    g.fill(2, 3, 1, 10, WHITE);
    g.fill(2, 12, 12, 1, GRAY);
    g.fill(13, 3, 1, 10, GRAY);
    g
}

fn glyph_image() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 3, 14, 10, Color::rgb(0xa0c8f0));
    g.frame(1, 3, 14, 10, BLACK);
    g.fill(3, 5, 2, 2, YELLOW);
    g.fill(2, 11, 12, 2, GREEN);
    g.line((2, 11), (7, 6), GREEN);
    g.line((7, 6), (11, 10), GREEN);
    g.fill(9, 11, 5, 2, TEAL);
    g
}

fn glyph_menu() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 4, SILVER);
    g.frame(1, 2, 14, 4, BLACK);
    g.fill(3, 4, 3, 1, BLACK);
    g.fill(7, 4, 2, 1, BLACK);
    g
}

fn glyph_popup() -> Glyph {
    let mut g = Glyph::new();
    g.fill(2, 4, 12, 9, WHITE);
    g.frame(2, 4, 12, 9, BLACK);
    g.fill(3, 5, 10, 1, SILVER);
    g.fill(4, 7, 6, 1, BLACK);
    g.fill(4, 9, 5, 1, GRAY);
    g.fill(4, 11, 7, 1, GRAY);
    g
}

fn glyph_page() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 6, 14, 8, SILVER);
    g.frame(1, 6, 14, 8, BLACK);
    g.fill(2, 7, 12, 6, WHITE);
    g.fill(2, 2, 5, 5, SILVER);
    g.frame(2, 2, 5, 5, BLACK);
    g.fill(8, 3, 5, 4, WHITE);
    g.frame(8, 3, 5, 4, BLACK);
    g
}

fn glyph_list() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, WHITE);
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 3, SILVER);
    g.fill(2, 6, 5, 1, BLACK);
    g.fill(8, 6, 5, 1, BLACK);
    for y in [8, 10, 12] {
        g.fill(2, y, 12, 1, GRAY);
    }
    g
}

fn glyph_tree() -> Glyph {
    let mut g = Glyph::new();
    g.fill(7, 2, 1, 10, GRAY);
    g.fill(3, 4, 5, 1, GRAY);
    g.fill(3, 8, 5, 1, GRAY);
    g.fill(2, 3, 3, 3, SILVER);
    g.frame(2, 3, 3, 3, BLACK);
    g.fill(2, 7, 3, 3, SILVER);
    g.frame(2, 7, 3, 3, BLACK);
    g.fill(9, 10, 3, 4, SILVER);
    g.frame(9, 10, 3, 4, BLACK);
    g
}

fn glyph_scroll() -> Glyph {
    let mut g = Glyph::new();
    g.fill(4, 1, 8, 14, SILVER);
    g.frame(4, 1, 8, 14, BLACK);
    g.fill(6, 3, 4, 3, WHITE);
    g.frame(6, 3, 4, 3, GRAY);
    g.line((7, 4), (8, 3), BLACK);
    g.line((7, 4), (8, 5), BLACK);
    g.fill(6, 10, 4, 3, WHITE);
    g.frame(6, 10, 4, 3, GRAY);
    g
}

fn glyph_splitter() -> Glyph {
    let mut g = Glyph::new();
    g.fill(7, 1, 2, 14, SILVER);
    g.frame(7, 1, 2, 14, BLACK);
    g.play(3, 4, 8, GRAY);
    g.fill(10, 4, 1, 8, GRAY);
    g.fill(11, 5, 1, 6, GRAY);
    g.fill(12, 6, 1, 4, GRAY);
    g
}

fn glyph_progress() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 5, 14, 6, WHITE);
    g.frame(1, 5, 14, 6, BLACK);
    g.fill(2, 6, 6, 4, NAVY);
    g
}

fn glyph_track() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 8, 14, 2, GRAY);
    g.fill(1, 8, 14, 1, DARK);
    g.fill(6, 4, 4, 9, SILVER);
    g.frame(6, 4, 4, 9, BLACK);
    g
}

fn glyph_combo() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 4, 11, 8, WHITE);
    g.frame(1, 4, 11, 8, BLACK);
    g.fill(2, 5, 9, 1, GRAY);
    g.fill(2, 5, 1, 6, GRAY);
    g.fill(12, 4, 3, 8, SILVER);
    g.frame(12, 4, 3, 8, BLACK);
    g.line((12, 7), (13, 8), BLACK);
    g.line((14, 7), (13, 8), BLACK);
    g
}

fn glyph_folder() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 5, 14, 9, YELLOW);
    g.frame(1, 5, 14, 9, BLACK);
    g.fill(1, 3, 6, 3, YELLOW);
    g.frame(1, 3, 6, 3, BLACK);
    g.fill(2, 7, 12, 1, WHITE);
    g
}

fn glyph_cpp() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g);
    g.fill(5, 6, 2, 5, BLUE);
    g.fill(7, 6, 2, 1, BLUE);
    g.fill(7, 10, 2, 1, BLUE);
    g.fill(9, 8, 1, 1, BLACK);
    g.fill(10, 6, 2, 5, BLUE);
    g.fill(12, 6, 1, 1, BLUE);
    g.fill(12, 10, 1, 1, BLUE);
    g
}

fn glyph_header() -> Glyph {
    let mut g = Glyph::new();
    page(&mut g);
    g.fill(5, 5, 6, 2, NAVY);
    g.fill(5, 8, 6, 1, GRAY);
    g.fill(5, 10, 5, 1, GRAY);
    g.fill(5, 12, 4, 1, GRAY);
    g
}

fn glyph_class() -> Glyph {
    let mut g = Glyph::new();
    g.fill(1, 2, 14, 12, WHITE);
    g.frame(1, 2, 14, 12, BLACK);
    g.fill(2, 3, 12, 3, SILVER);
    g.fill(2, 6, 12, 1, BLACK);
    g.fill(4, 4, 4, 1, NAVY);
    g.fill(2, 8, 12, 1, GRAY);
    g.fill(2, 10, 12, 1, GRAY);
    g.fill(2, 12, 12, 1, GRAY);
    g.fill(7, 7, 1, 6, BLACK);
    g
}

/// Indices of the 32×32 New Items glyphs, one per object kind.
pub mod item {
    pub const APPLICATION: usize = 0;
    pub const COMPONENT: usize = 1;
    pub const CONSOLE: usize = 2;
    pub const DATA_MODULE: usize = 3;
    pub const DLL: usize = 4;
    pub const FORM: usize = 5;
    pub const FRAME: usize = 6;
    pub const PACKAGE: usize = 7;
    pub const GROUP: usize = 8;
    pub const REPORT: usize = 9;
    pub const RESOURCE: usize = 10;
    pub const SERVICE: usize = 11;
    pub const THREAD: usize = 12;
    pub const UNIT: usize = 13;
}

/// A 32×32 RGBA scratch image, the large-icon counterpart of [`Glyph`].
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

    /// A 16×16 version made by averaging each 2×2 block, for the small-icon views.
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

/// The 32×32 object-repository glyphs and their 16×16 small-view versions.
pub fn item_images() -> (ImageList, ImageList) {
    let builders: [fn() -> BigGlyph; 14] = [
        item_application,
        item_component,
        item_console,
        item_data_module,
        item_dll,
        item_form,
        item_frame,
        item_package,
        item_group,
        item_report,
        item_resource,
        item_service,
        item_thread,
        item_unit,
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

fn item_window(g: &mut BigGlyph, x: i32, y: i32) {
    g.fill(x, y, 26, 20, SILVER);
    g.frame(x, y, 26, 20, BLACK);
    g.fill(x + 1, y + 1, 24, 5, NAVY);
    g.fill(x + 2, y + 2, 6, 1, WHITE);
    g.fill(x + 1, y + 6, 24, 13, WHITE);
}

fn item_application() -> BigGlyph {
    let mut g = BigGlyph::new();
    item_window(&mut g, 3, 5);
    g.fill(6, 14, 12, 7, SILVER);
    g.frame(6, 14, 12, 7, BLACK);
    g.fill(7, 15, 10, 1, WHITE);
    g
}

fn item_component() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(5, 12, 14, 12, SILVER);
    g.frame(5, 12, 14, 12, BLACK);
    g.fill(9, 8, 14, 12, WHITE);
    g.frame(9, 8, 14, 12, BLACK);
    g.fill(13, 4, 14, 12, SILVER);
    g.frame(13, 4, 14, 12, BLACK);
    g.fill(16, 7, 8, 1, GRAY);
    g.fill(16, 10, 6, 1, GRAY);
    g
}

fn item_console() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(3, 6, 26, 20, BLACK);
    g.frame(3, 6, 26, 20, GRAY);
    g.fill(6, 10, 3, 3, GREEN);
    g.fill(10, 11, 9, 1, GREEN);
    g.fill(6, 16, 5, 1, SILVER);
    g.fill(6, 19, 8, 1, SILVER);
    g
}

fn item_data_module() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(5, 7, 22, 5, SILVER);
    g.fill(5, 12, 22, 12, WHITE);
    g.frame(5, 7, 22, 19, BLACK);
    g.fill(5, 10, 22, 1, GRAY);
    g.fill(5, 16, 22, 1, GRAY);
    g.fill(5, 22, 22, 1, GRAY);
    // The cylinder's ellipse ends, drawn as stepped rows.
    for (i, width) in [(0, 22), (1, 24), (2, 22)] {
        g.fill(5 + i, 4 + i, width, 1, SILVER);
    }
    g
}

fn item_dll() -> BigGlyph {
    let mut g = BigGlyph::new();
    item_window(&mut g, 3, 3);
    g.fill(8, 12, 16, 11, SILVER);
    g.frame(8, 12, 16, 11, BLACK);
    g.fill(11, 15, 10, 2, NAVY);
    g.fill(11, 19, 7, 1, GRAY);
    g
}

fn item_form() -> BigGlyph {
    let mut g = BigGlyph::new();
    item_window(&mut g, 3, 5);
    g.fill(7, 14, 4, 3, WHITE);
    g.frame(7, 14, 4, 3, GRAY);
    g.fill(15, 14, 9, 2, WHITE);
    g.frame(15, 14, 9, 2, GRAY);
    g.fill(7, 20, 17, 2, WHITE);
    g.frame(7, 20, 17, 2, GRAY);
    g
}

fn item_frame() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(4, 7, 24, 18, WHITE);
    g.frame(4, 7, 24, 18, BLACK);
    // Corner brackets, a frame's design-time marks.
    for (x, y) in [(2, 5), (24, 5), (2, 20), (24, 20)] {
        g.fill(x, y, 6, 2, NAVY);
        g.fill(x, y, 2, 6, NAVY);
    }
    g
}

fn item_package() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(4, 9, 24, 16, Color::rgb(0xc08040));
    g.frame(4, 9, 24, 16, BLACK);
    g.fill(4, 9, 24, 4, Color::rgb(0xe0b060));
    g.fill(14, 9, 4, 16, SILVER);
    g.frame(14, 9, 4, 16, GRAY);
    g
}

fn item_group() -> BigGlyph {
    let mut g = BigGlyph::new();
    for (x, y) in [(3, 9), (6, 6), (9, 3)] {
        g.fill(x, y, 20, 14, YELLOW);
        g.frame(x, y, 20, 14, BLACK);
        g.fill(x, y - 3, 8, 3, YELLOW);
        g.frame(x, y - 3, 8, 3, BLACK);
    }
    g
}

fn item_report() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(6, 3, 20, 26, WHITE);
    g.frame(6, 3, 20, 26, BLACK);
    g.fill(9, 8, 14, 2, NAVY);
    g.fill(9, 21, 3, 6, BLUE);
    g.fill(14, 17, 3, 10, GREEN);
    g.fill(19, 13, 3, 14, RED);
    g
}

fn item_resource() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(5, 6, 22, 20, SILVER);
    g.frame(5, 6, 22, 20, BLACK);
    g.fill(7, 8, 18, 6, WHITE);
    g.fill(9, 16, 14, 1, GRAY);
    g.fill(9, 19, 10, 1, GRAY);
    g.fill(18, 16, 4, 6, NAVY);
    g
}

fn item_service() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(8, 8, 16, 16, SILVER);
    g.frame(8, 8, 16, 16, BLACK);
    for (x, y, w, h) in [
        (11, 3, 10, 5),
        (11, 24, 10, 5),
        (3, 11, 5, 10),
        (24, 11, 5, 10),
    ] {
        g.fill(x, y, w, h, SILVER);
        g.frame(x, y, w, h, BLACK);
    }
    g.fill(14, 14, 4, 4, NAVY);
    g
}

fn item_thread() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.frame(6, 6, 18, 18, NAVY);
    g.frame(7, 7, 16, 16, NAVY);
    g.line((10, 10), (21, 21), GREEN);
    g.line((21, 21), (21, 15), GREEN);
    g.line((21, 21), (15, 21), GREEN);
    g
}

fn item_unit() -> BigGlyph {
    let mut g = BigGlyph::new();
    g.fill(4, 5, 16, 22, WHITE);
    g.frame(4, 5, 16, 22, BLACK);
    g.fill(11, 9, 16, 22, WHITE);
    g.frame(11, 9, 16, 22, BLACK);
    g.fill(14, 13, 10, 2, NAVY);
    g.fill(14, 17, 10, 1, GRAY);
    g.fill(14, 20, 8, 1, GRAY);
    g.fill(14, 23, 9, 1, GRAY);
    g
}
