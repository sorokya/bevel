//! Original 16×16 glyphs for the resource editor's toolbar, drawn from pixel patterns in
//! code. They are plain symbols (a page, a folder, a floppy, arrows and alignment bars) at
//! the roles a 2002 resource editor's buttons had; no product artwork is copied.

use bevel::{Color, Image, ImageList};

/// Indices into [`images`].
pub mod icon {
    pub const NEW: usize = 0;
    pub const OPEN: usize = 1;
    pub const SAVE: usize = 2;
    pub const CUT: usize = 3;
    pub const COPY: usize = 4;
    pub const PASTE: usize = 5;
    pub const UNDO: usize = 6;
    pub const REDO: usize = 7;
    pub const ALIGN_LEFT: usize = 8;
    pub const ALIGN_RIGHT: usize = 9;
    pub const ALIGN_TOP: usize = 10;
    pub const ALIGN_BOTTOM: usize = 11;
    pub const SAME_WIDTH: usize = 12;
    pub const SAME_HEIGHT: usize = 13;
    pub const CENTER: usize = 14;
    pub const TEST: usize = 15;
    pub const TAB_ORDER: usize = 16;
}

const INK: Color = Color::rgb(0x202020);
const PAPER: Color = Color::rgb(0xf8f8f8);
const BLUE: Color = Color::rgb(0x305090);
const GREEN: Color = Color::rgb(0x307040);
const RED: Color = Color::rgb(0x903030);
const YELLOW: Color = Color::rgb(0xe0c040);

/// The toolbar's images, in [`icon`] order.
pub fn images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for (rows, accent) in [
        (NEW, Some(BLUE)),
        (OPEN, Some(YELLOW)),
        (SAVE, Some(BLUE)),
        (CUT, Some(RED)),
        (COPY, None),
        (PASTE, Some(YELLOW)),
        (UNDO, Some(BLUE)),
        (REDO, Some(GREEN)),
        (ALIGN_LEFT, Some(BLUE)),
        (ALIGN_RIGHT, Some(BLUE)),
        (ALIGN_TOP, Some(BLUE)),
        (ALIGN_BOTTOM, Some(BLUE)),
        (SAME_WIDTH, Some(BLUE)),
        (SAME_HEIGHT, Some(BLUE)),
        (CENTER, Some(BLUE)),
        (TEST, Some(GREEN)),
        (TAB_ORDER, Some(BLUE)),
    ] {
        list.add(&glyph_image(rows, accent));
    }
    list
}

fn glyph_image(rows: &[&str], accent: Option<Color>) -> Image {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, pixel) in row.chars().enumerate() {
            if pixel == '.' {
                continue;
            }
            let color = match pixel {
                '+' => accent.unwrap_or(INK),
                'p' => PAPER,
                _ => INK,
            };
            let i = ((y + 2) * 16 + (x + 2)) * 4;
            rgba[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, 0xff]);
        }
    }
    Image::from_rgba(16, 16, rgba).expect("a 16×16 glyph")
}

const NEW: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+pppp+p+..",
    "..+pppppp+..",
    "..+pppp+p+..",
    "..+pppppp+..",
    "..+pppp+p+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const OPEN: &[&str] = &[
    "............",
    "..++++......",
    "..+pp+......",
    "..+pp+++++..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const SAVE: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+p++++p+..",
    "..+p+pp+p+..",
    "..+p++++p+..",
    "..+pppppp+..",
    "..+p++++p+..",
    "..+p++++p+..",
    "..++++++++..",
    "............",
    "............",
];

const CUT: &[&str] = &[
    "............",
    "..+......+..",
    "...+....+...",
    "....+..+....",
    ".....++.....",
    "......+.....",
    ".....+.+....",
    "....+...++..",
    "...+..++..+.",
    "..+..+....+.",
    "......+.....",
    "............",
];

const COPY: &[&str] = &[
    "............",
    "..+++++.....",
    "..+ppp+.....",
    "..+ppp+++++.",
    "..+ppp+ppp+.",
    "..+ppp+ppp+.",
    "..+++++ppp+.",
    "......+ppp+.",
    "......+ppp+.",
    "......+++++.",
    "............",
    "............",
];

const PASTE: &[&str] = &[
    "............",
    "....++++....",
    "..++++++++..",
    "..+p++++p+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+p++++p+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const UNDO: &[&str] = &[
    "............",
    "............",
    "....++......",
    "...+++......",
    "..+++++++...",
    "...++...+...",
    "....+...+...",
    "........+...",
    ".....++++...",
    "............",
    "............",
    "............",
];

const REDO: &[&str] = &[
    "............",
    "............",
    "......++....",
    "......+++...",
    "...+++++++..",
    "...+...++...",
    "...+...+....",
    "...+........",
    "...++++.....",
    "............",
    "............",
    "............",
];

const ALIGN_LEFT: &[&str] = &[
    "............",
    "..+.........",
    "..+..++++...",
    "..+..++++...",
    "..+.........",
    "..+..++++++.",
    "..+..++++++.",
    "..+.........",
    "..+..++++...",
    "..+..++++...",
    "..+.........",
    "............",
];

const ALIGN_RIGHT: &[&str] = &[
    "............",
    ".........+..",
    "...++++..+..",
    "...++++..+..",
    ".........+..",
    ".++++++..+..",
    ".++++++..+..",
    ".........+..",
    "...++++..+..",
    "...++++..+..",
    ".........+..",
    "............",
];

const ALIGN_TOP: &[&str] = &[
    "............",
    "............",
    "..++++++++..",
    "............",
    "..++...++...",
    "..++...++...",
    "..++...++...",
    "............",
    "..++++..++..",
    "..++++..++..",
    "............",
    "............",
];

const ALIGN_BOTTOM: &[&str] = &[
    "............",
    "............",
    "..++++..++..",
    "..++++..++..",
    "............",
    "..++...++...",
    "..++...++...",
    "..++...++...",
    "............",
    "..++++++++..",
    "............",
    "............",
];

const SAME_WIDTH: &[&str] = &[
    "............",
    "..++++++++..",
    "..+......+..",
    "..++++++++..",
    "............",
    "..++++++++..",
    "..++++++++..",
    "..++++++++..",
    "............",
    "..++++++++..",
    "..+......+..",
    "..++++++++..",
];

const SAME_HEIGHT: &[&str] = &[
    "............",
    "..+++++++...",
    "..+.....+...",
    "..+++++++...",
    "....+.......",
    "..+++++++...",
    "..+.....+...",
    "..+++++++...",
    "....+.......",
    "..+++++++...",
    "..+.....+...",
    "..+++++++...",
];

const CENTER: &[&str] = &[
    "............",
    "......+.....",
    "......+.....",
    "...++++++...",
    "...++++++...",
    "......+.....",
    "......+.....",
    "......+.....",
    "...++++++...",
    "...++++++...",
    "......+.....",
    "............",
];

const TEST: &[&str] = &[
    "............",
    "..+++++.....",
    "..+ppp++....",
    "..+ppppp+...",
    "..+pppppp+..",
    "..+ppppppp+.",
    "..+pppppp+..",
    "..+ppppp+...",
    "..+ppp++....",
    "..+++++.....",
    "............",
    "............",
];

const TAB_ORDER: &[&str] = &[
    "............",
    "..+++++.....",
    "..+ppp+.....",
    "..+p+p+.....",
    "..+p+p+.....",
    "..+ppp+.....",
    "..+++++.....",
    "............",
    "..+++++.....",
    "..+ppp+.....",
    "..+ppp+.....",
    "..+++++.....",
];

/// Indices into [`tree_images`].
pub mod tree_icon {
    pub const RC_FILE: usize = 0;
    pub const FOLDER_CLOSED: usize = 1;
    pub const FOLDER_OPEN: usize = 2;
    pub const ACCELERATOR: usize = 3;
    pub const DIALOG: usize = 4;
    pub const ICON: usize = 5;
    pub const MENU: usize = 6;
    pub const STRINGS: usize = 7;
    pub const VERSION: usize = 8;
}

/// The Resource View's images: the project file, closed/open folders and one original glyph
/// per resource type.
pub fn tree_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for (rows, accent) in [
        (RC_FILE, Some(BLUE)),
        (FOLDER_CLOSED, Some(YELLOW)),
        (FOLDER_OPEN, Some(YELLOW)),
        (KEYCAP, Some(BLUE)),
        (WINDOW, Some(BLUE)),
        (PICTURE, Some(GREEN)),
        (MENUBAR, Some(BLUE)),
        (SHEET, Some(GREEN)),
        (TAG, Some(RED)),
    ] {
        list.add(&glyph_image(rows, accent));
    }
    list
}

/// Indices into [`control_images`]: the Controls palette, Pointer first, then the ten
/// controls in [`crate::model::ControlKind::PALETTE`] order.
#[allow(dead_code)]
pub mod control_icon {
    pub const POINTER: usize = 0;
    pub const BUTTON: usize = 1;
    pub const EDIT: usize = 2;
    pub const STATIC: usize = 3;
    pub const GROUP: usize = 4;
    pub const CHECK: usize = 5;
    pub const RADIO: usize = 6;
    pub const COMBO: usize = 7;
    pub const LIST: usize = 8;
    pub const SCROLL: usize = 9;
    pub const PICTURE: usize = 10;
}

/// The Controls palette's original 16 × 16 images, in [`control_icon`] order.
pub fn control_images() -> Vec<Image> {
    let mut images = Vec::new();
    for (rows, accent) in [
        (POINTER, Some(BLUE)),
        (PUSHBUTTON, Some(BLUE)),
        (EDITBOX, Some(BLUE)),
        (STATICTEXT, None),
        (GROUPBOX, Some(BLUE)),
        (CHECKBOX, Some(GREEN)),
        (RADIOBUTTON, Some(GREEN)),
        (COMBOBOX, Some(BLUE)),
        (LISTBOX, Some(BLUE)),
        (SCROLLBAR, Some(BLUE)),
        (IMAGE, Some(GREEN)),
    ] {
        images.push(glyph_image(rows, accent));
    }
    images
}

const RC_FILE: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+pp+++++..",
    "..+pppppp+..",
    "..+pp+++++..",
    "..+pppppp+..",
    "..+pp+++++..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
];

const FOLDER_CLOSED: &[&str] = &[
    "............",
    "..++++......",
    "..+pp+......",
    "..+pp+++++..",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+++++++++.",
    "............",
    "............",
];

const FOLDER_OPEN: &[&str] = &[
    "............",
    "..++++......",
    "..+pp+......",
    "..+pp+++++..",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+pppppppp+",
    "..+ppppppp+.",
    "..+ppppppp+.",
    "..+++++++++.",
    "............",
    "............",
];

const KEYCAP: &[&str] = &[
    "............",
    "...++++++...",
    "...+pppp+...",
    "...+p++p+...",
    "...+pppp+...",
    "...++++++...",
    "....+..+....",
    "...++++++...",
    "............",
    "............",
    "............",
    "............",
];

const WINDOW: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+p++++p+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const PICTURE: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+ppp++p+..",
    "..+pp+++++..",
    "..+pppppp+..",
    "..+p++ppp+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const MENUBAR: &[&str] = &[
    "............",
    "..+++++++++.",
    "..+p+p+p+p+.",
    "..+++++++++.",
    "......+ppp+.",
    "......+ppp+.",
    "......+ppp+.",
    "......+++++.",
    "............",
    "............",
    "............",
    "............",
];

const SHEET: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+p+p+p++..",
    "..+pppppp+..",
    "..+p+p+p++..",
    "..+pppppp+..",
    "..+p+p+p++..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
];

const TAG: &[&str] = &[
    "............",
    "..+++++.....",
    "..+ppp+++++.",
    "..+ppppppp+.",
    "..+p+++++p+.",
    "..+ppppppp+.",
    "..+p+++++p+.",
    "..+ppppppp+.",
    "..+++++++++.",
    "............",
    "............",
    "............",
];

const POINTER: &[&str] = &[
    "...+........",
    "...++.......",
    "...+++......",
    "...++++.....",
    "...+++++....",
    "...++++++...",
    "...+++++++..",
    "...+++++++..",
    "...+++++....",
    "...+++.+....",
    "..++...++...",
    "..+.....+...",
];

const PUSHBUTTON: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+p++++p+..",
    "..+p+pp+p+..",
    "..+p++++p+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
    "............",
    "............",
];

const EDITBOX: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+pppp+p+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
    "............",
    "............",
];

const STATICTEXT: &[&str] = &[
    "............",
    "............",
    "...+........",
    "..+++.......",
    "..+p+.......",
    ".+++++......",
    ".+ppp+......",
    "............",
    "............",
    "............",
    "............",
    "............",
];

const GROUPBOX: &[&str] = &[
    "............",
    "..+++++++...",
    "..+.....+...",
    "..+.....+...",
    "..........+.",
    "..+.......+.",
    "..+.......+.",
    "..+.......+.",
    "..+++++++++.",
    "............",
    "............",
    "............",
];

const CHECKBOX: &[&str] = &[
    "............",
    "............",
    "..+++++.....",
    "..+ppp+..+..",
    "..+p+p+.+.+.",
    "..+ppp+.+.+.",
    "..+++++..+..",
    "............",
    "............",
    "............",
    "............",
    "............",
];

const RADIOBUTTON: &[&str] = &[
    "............",
    "............",
    "...+++++....",
    "..+p...p+...",
    "..+p+++p+...",
    "..+p+++p+...",
    "...+p+p+....",
    "....+++.....",
    "............",
    "............",
    "............",
    "............",
];

const COMBOBOX: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "..+ppp++p+..",
    "..+ppp++++..",
    "..++++++++..",
    "............",
    "............",
    "............",
    "............",
];

const LISTBOX: &[&str] = &[
    "............",
    "..+++++++++.",
    "..+ppppppp+.",
    "..+p+++++p+.",
    "..+ppppppp+.",
    "..+p+++++p+.",
    "..+ppppppp+.",
    "..+++++++++.",
    "............",
    "............",
    "............",
    "............",
];

const SCROLLBAR: &[&str] = &[
    "............",
    "..+++++.....",
    "..+ppp+.....",
    "..++p++.....",
    "..+ppp+.....",
    "..+++++.....",
    "..+ppp+.....",
    "..+ppp+.....",
    "..+ppp+.....",
    "..+++++.....",
    "............",
    "............",
];

const IMAGE: &[&str] = &[
    "............",
    "..++++++++..",
    "..+pppppp+..",
    "..+ppp++p+..",
    "..+pp+++++..",
    "..+pppppp+..",
    "..+p++ppp+..",
    "..+pppppp+..",
    "..++++++++..",
    "............",
    "............",
    "............",
];
