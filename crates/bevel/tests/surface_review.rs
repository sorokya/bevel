//! Headless review pictures for the DesignSurface and PropertyGrid additions in every
//! built-in theme and its dark scheme. Writes PNGs to `target/review/`.

#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use bevel::{
    Application, Color, DesignItem, DesignSurface, Font, Image, OutlineStyle, PropertyGrid,
    PropertyRow, Rect, Theme, Ui, Value, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

struct ReviewApp;

fn picture_background() -> Image {
    let (w, h) = (100u32, 75u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: u32, y: u32, color: Color| {
        if x < w && y < h {
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, color.a]);
        }
    };
    let rect =
        |x: u32, y: u32, rw: u32, rh: u32, color: Color, put: &mut dyn FnMut(u32, u32, Color)| {
            for yy in y..y + rh {
                for xx in x..x + rw {
                    put(xx, yy, color);
                }
            }
        };
    let backdrop = Color::rgb(0x203859);
    let panel = Color::rgb(0xd4d0c8);
    let highlight = Color::rgb(0xffffff);
    let shadow = Color::rgb(0x808080);
    let dark = Color::rgb(0x101010);
    let navy = Color::rgb(0x000080);
    let gold = Color::rgb(0xf0b040);
    let green = Color::rgb(0x50a050);
    rect(0, 0, w, h, backdrop, &mut put);
    // A pixel-art dialog window.
    rect(6, 5, 88, 64, dark, &mut put);
    rect(7, 6, 86, 62, panel, &mut put);
    rect(7, 6, 86, 1, highlight, &mut put);
    rect(7, 6, 1, 62, highlight, &mut put);
    rect(92, 6, 1, 62, shadow, &mut put);
    rect(7, 67, 86, 1, shadow, &mut put);
    // Title bar gradient and title pixels.
    for x in 8..92 {
        let t = (x - 8) as u8;
        let color = Color::rgb(u32::from(t / 3) * 0x10000 + 0x0080 * 0x100 + 0x80);
        put(x, 7, color);
        put(x, 18, color);
    }
    rect(8, 8, 84, 10, navy, &mut put);
    rect(12, 11, 30, 3, highlight, &mut put);
    // Close button box.
    rect(82, 9, 8, 8, panel, &mut put);
    rect(83, 10, 6, 6, dark, &mut put);
    rect(84, 11, 4, 4, panel, &mut put);
    // List panel.
    rect(12, 26, 44, 32, highlight, &mut put);
    rect(12, 26, 44, 1, dark, &mut put);
    rect(12, 26, 1, 32, dark, &mut put);
    rect(55, 26, 1, 32, shadow, &mut put);
    rect(12, 57, 44, 1, shadow, &mut put);
    for row in 0..4u32 {
        rect(15, 29 + row * 6, 6, 4, gold, &mut put);
        rect(24, 30 + row * 6, 26 - row * 2, 2, dark, &mut put);
    }
    // Side field and buttons.
    rect(58, 28, 26, 10, highlight, &mut put);
    rect(58, 28, 26, 1, dark, &mut put);
    rect(58, 37, 26, 1, shadow, &mut put);
    rect(58, 28, 1, 10, dark, &mut put);
    rect(83, 28, 1, 10, shadow, &mut put);
    rect(58, 42, 26, 12, green, &mut put);
    rect(59, 43, 24, 10, Color::rgb(0x80d080), &mut put);
    rect(58, 58, 26, 10, panel, &mut put);
    rect(58, 58, 26, 1, highlight, &mut put);
    rect(58, 67, 26, 1, shadow, &mut put);
    Image::from_rgba(w, h, rgba).expect("valid background image")
}

fn preview_picture() -> Image {
    let (w, h) = (40u32, 28u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let color = if x < 4 || y < 4 || x >= w - 4 || y >= h - 4 {
                Color::rgb(0x203859)
            } else if (x / 4 + y / 4) % 2 == 0 {
                Color::rgb(0xf0b040)
            } else {
                Color::rgb(0xd4d0c8)
            };
            rgba[i..i + 4].copy_from_slice(&[color.r, color.g, color.b, color.a]);
        }
    }
    Image::from_rgba(w, h, rgba).expect("valid preview image")
}

fn rows() -> Vec<PropertyRow> {
    vec![
        PropertyRow::picture("Picture", preview_picture()).id(1),
        PropertyRow::color("Color", Color::rgb(0x203859))
            .id(2)
            .color_name("Theme Navy")
            .palette([
                ("Theme Navy", Color::rgb(0x203859)),
                ("Gold", Color::rgb(0xf0b040)),
                ("Panel", Color::rgb(0xd4d0c8)),
            ]),
        PropertyRow::multiline(
            "Message",
            "Buy 3 apples for 30 gold.\nOvertime? Ask the shopkeeper.",
        )
        .id(3),
        PropertyRow::integer("Width", 9, 0, 4000)
            .id(4)
            .default_value(Value::Integer(5)),
        PropertyRow::text("Action", "shop.buy")
            .id(5)
            .different(true),
        PropertyRow::text("Hint", "game.BuyItemS").id(6),
        PropertyRow::ellipsis("Click Area", "Buy button").id(7),
        PropertyRow::read_only("Kind", "Button").id(8),
    ]
}

impl Application for ReviewApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
        {
            ui.set_theme_font(
                "bevel XP Sans",
                Font::from_bytes(XP_FONT).expect("the XP strike"),
            );
            ui.set_theme_font(
                "bevel Caption Sans",
                Font::from_bytes(CAPTION_FONT).expect("the caption strike"),
            );
            ui.set_theme_font(
                "bevel UI Sans",
                Font::from_bytes(VISTA_FONT).expect("the Vista strike"),
            );
            ui.set_theme_font(
                "bevel Vista UI Sans",
                Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike"),
            );
        }
        let mut form = ui
            .form()
            .caption("Screen Editor Review")
            .position(4, 4)
            .size(1016, 752);
        let surface = form.add(
            DesignSurface::new()
                .bounds(10, 10, 470, 340)
                .bare(true)
                .form_bounds(100, 75)
                .with_background(picture_background())
                .with_zoom(4)
                .on_event(|_| ()),
        );
        let mut grid = PropertyGrid::new().bounds(490, 10, 500, 620);
        for row in rows() {
            grid = grid.row(row);
        }
        grid.set_selected(bevel::PropertyId::new(2));
        form.add(grid);
        form.add(
            bevel::Label::new("Bare 100 x 75 screen at 4x zoom; click areas, outline, picture, named color, multiline, changed and (different) rows.")
                .bounds(10, 660, 980, 20),
        );
        ui[surface].set_items(vec![
            DesignItem::area(1, Rect::new(10, 8, 80, 14), "Window title"),
            DesignItem::area(2, Rect::new(12, 26, 44, 32), "Item list").handles(false),
            DesignItem::outline(3, Rect::new(58, 42, 26, 12)),
            DesignItem::area(4, Rect::new(58, 58, 26, 10), "Buy"),
            DesignItem::outline_style(
                DesignItem::outline(5, Rect::new(78, 8, 12, 10)),
                OutlineStyle::Thin,
            )
            .hidden(true),
        ]);
        ui[surface].set_selection(vec![bevel::DesignId::new(3)]);
        ReviewApp
    }

    fn update(&mut self, _: (), _: &mut Ui<()>) {}
}

fn review_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/review");
    std::fs::create_dir_all(&dir).expect("create target/review");
    dir
}

fn save(theme: Theme, scheme: Option<&str>, name: &str) {
    let mut h = Harness::<ReviewApp>::new(1024, 768).expect("a GPU adapter");
    h.ui().set_theme(theme);
    if let Some(scheme_name) = scheme {
        let scheme = h
            .ui()
            .theme()
            .and_then(|theme| theme.scheme(scheme_name))
            .cloned()
            .unwrap_or_else(|| panic!("scheme {scheme_name} exists"));
        h.ui().set_scheme(scheme);
    }
    let image = h.render();
    image
        .save_png(&review_dir().join(name))
        .expect("write review picture");
}

#[test]
fn writes_review_pictures_for_every_theme_and_dark_scheme() {
    save(Theme::classic(), None, "r10_surface_classic.png");
    save(
        Theme::classic(),
        Some("Classic Dark"),
        "r10_surface_classic_dark.png",
    );
    #[cfg(feature = "theme-xp")]
    {
        save(
            Theme::try_xp().expect("the XP theme is embedded"),
            None,
            "r10_surface_xp.png",
        );
        save(
            Theme::try_xp().expect("the XP theme is embedded"),
            Some("Luna Dark"),
            "r10_surface_xp_dark.png",
        );
    }
    #[cfg(feature = "theme-vista")]
    {
        save(
            Theme::try_vista().expect("the Vista theme is embedded"),
            None,
            "r10_surface_vista.png",
        );
        save(
            Theme::try_vista().expect("the Vista theme is embedded"),
            Some("Aero Dark"),
            "r10_surface_vista_dark.png",
        );
    }
}
