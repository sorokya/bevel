//! Toolbars, status bars and images: their look in both schemes (raised and flat buttons,
//! checked, hot, disabled), clicks, grouped buttons, drop-down menus, and the size grip.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Align, Application, FormId, Handle, Image, ImageList, ImageView, Menu, MenuItem, Point, Scheme,
    StatusBar, StatusPanel, ToolBar, ToolButton, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const ICONS: &[u8] = include_bytes!("../../../assets/icons/icons16.bmp");

// Indices in icons16.bmp.
const BACK: usize = 7;
const FORWARD: usize = 8;
const UP: usize = 6;
const CUT: usize = 9;
const COPY: usize = 10;
const PASTE: usize = 11;
const DELETE: usize = 12;
const PROPERTIES: usize = 13;
const VIEWS: usize = 14;
const FOLDER: usize = 0;
const PICTURE: usize = 15;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Back,
    Cut,
    Copy,
    Align(u8),
    View(u8),
    Panel(usize),
}

struct Bars {
    log: Vec<Msg>,
    form: FormId,
    raised: Handle<ToolBar<Msg>>,
    flat: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
}

fn icons() -> ImageList {
    let strip = Image::from_bmp(ICONS)
        .expect("a valid BMP")
        .with_auto_color_key();
    let mut list = ImageList::new(16, 16);
    list.add_strip(&strip);
    list
}

impl Application for Bars {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let images = icons();
        let views = Menu::new()
            .item(MenuItem::new("&List").on_click(Msg::View(0)))
            .item(MenuItem::new("&Details").on_click(Msg::View(1)));
        let mut form = ui.form().caption("Bars").position(4, 4).size(392, 252);
        let id = form.id();
        let raised = form.add(
            ToolBar::new()
                .with_images(images.clone())
                .button(ToolButton::new("Back").image(BACK).on_click(Msg::Back))
                .button(ToolButton::new("Forward").image(FORWARD).enabled(false))
                .button(ToolButton::new("Up").image(UP))
                .button(ToolButton::separator())
                .button(ToolButton::new("Cut").image(CUT).on_click(Msg::Cut))
                .button(ToolButton::new("Copy").image(COPY).on_click(Msg::Copy))
                .button(ToolButton::new("Paste").image(PASTE).enabled(false))
                .button(ToolButton::new("Delete").image(DELETE))
                .button(ToolButton::separator())
                .button(
                    ToolButton::check("Left")
                        .image(PROPERTIES)
                        .grouped(true)
                        .down(true)
                        .on_click(Msg::Align(0)),
                )
                .button(
                    ToolButton::check("Right")
                        .image(FOLDER)
                        .grouped(true)
                        .on_click(Msg::Align(1)),
                )
                .button(ToolButton::separator())
                .button(ToolButton::drop_down("Views", views.clone()).image(VIEWS)),
        );
        let flat = form.add(
            ToolBar::new()
                .flat(true)
                .list(true)
                .show_captions(true)
                .with_images(images.clone())
                .button(ToolButton::new("Back").image(BACK))
                .button(ToolButton::new("Up").image(UP))
                .button(ToolButton::separator())
                .button(ToolButton::drop_down("Views", views).image(VIEWS))
                .button(ToolButton::new("Paste").image(PASTE).enabled(false)),
        );
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("12 object(s)").width(150))
                .panel(StatusPanel::new("1.44 MB").width(80))
                .panel(StatusPanel::new("My Computer")),
        );
        let picture = images.get(PICTURE).expect("the picture icon").clone();
        form.add(ImageView::new(picture.clone()).bounds(8, 70, 40, 40));
        form.add(
            ImageView::new(picture.clone())
                .stretch(true)
                .bounds(56, 70, 64, 64),
        );
        form.add(
            ImageView::new(picture)
                .stretch(true)
                .proportional(true)
                .center(true)
                .bounds(128, 70, 100, 48),
        );
        let captions = form.add(
            ToolBar::new()
                .show_captions(true)
                .with_images(images)
                .align(Align::None)
                .bounds(240, 70, 140, 43)
                .button(ToolButton::new("Cut").image(CUT))
                .button(ToolButton::new("Copy").image(COPY))
                .button(ToolButton::new("Paste").image(PASTE).enabled(false)),
        );
        let _ = captions;
        Bars {
            log: Vec::new(),
            form: id,
            raised,
            flat,
            status,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Bars> {
    Harness::new(400, 300).expect("a GPU adapter")
}

#[test]
fn renders_in_both_schemes() {
    let mut h = harness();
    h.assert_snapshot("bars_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("bars_classic");
}

#[test]
fn toolbars_take_the_measured_sizes() {
    let h = harness();
    let raised = h.widget_rect(h.app().raised).unwrap();
    let flat = h.widget_rect(h.app().flat).unwrap();
    let status = h.widget_rect(h.app().status).unwrap();
    assert_eq!(raised.height, 29);
    assert_eq!(flat.y, raised.bottom());
    assert_eq!(status.height, 20);
    assert_eq!(status.width, raised.width);
}

#[test]
fn clicks_and_disabled_buttons() {
    let mut h = harness();
    let r = h.widget_rect(h.app().raised).unwrap();
    // Buttons are 23 wide from the left edge, 4 px below the top.
    let button = |i: i32| Point::new(r.x + 23 * i + 11, r.y + 15);
    h.click(button(0));
    h.click(button(1));
    assert_eq!(h.app().log, [Msg::Back], "Forward is disabled");
    // Held down and dragged off, a button doesn't click.
    h.drag(button(0), Point::new(r.x + 300, r.y + 100));
    assert_eq!(h.app().log.len(), 1);
}

#[test]
fn grouped_check_buttons() {
    let mut h = harness();
    let raised = h.app().raised;
    let r = h.widget_rect(raised).unwrap();
    // After 3 buttons, a separator, 4 buttons and a separator: x = 7×23 + 16.
    let right = Point::new(r.x + 7 * 23 + 16 + 23 + 11, r.y + 15);
    h.click(right);
    assert!(h.ui()[raised].is_down(10) && !h.ui()[raised].is_down(9));
    h.assert_snapshot("toolbar_checked");
    h.click(right);
    assert!(h.ui()[raised].is_down(10), "stays down");
    assert_eq!(h.app().log, [Msg::Align(1), Msg::Align(1)]);
}

#[test]
fn flat_buttons_light_up_under_the_pointer() {
    let mut h = harness();
    let r = h.widget_rect(h.app().flat).unwrap();
    h.pointer_move(Point::new(r.x + 10, r.y + 10));
    h.assert_snapshot("toolbar_flat_hot");
    h.pointer_move(Point::new(r.x + 10, r.y + 60));
    h.pointer_down();
    h.pointer_up();
}

#[test]
fn the_drop_down_arrow_opens_a_menu() {
    let mut h = harness();
    let r = h.widget_rect(h.app().raised).unwrap();
    // Nine buttons and two separators before it; 23 px plus the 11 px arrow part.
    let views = r.x + 9 * 23 + 16 + 8;
    // A click on the button part sends nothing (it has no message).
    h.click(Point::new(views + 11, r.y + 15));
    assert!(h.app().log.is_empty());
    h.click(Point::new(views + 23 + 5, r.y + 15));
    h.assert_snapshot("toolbar_drop_down");
    // The menu opens at the button's bottom-left: items are 17 px, 3 px down.
    h.click(Point::new(views + 20, r.y + 26 + 3 + 17 + 8));
    assert_eq!(h.app().log, [Msg::View(1)]);
}

#[test]
fn the_size_grip_resizes_the_window() {
    let mut h = harness();
    let form = h.app().form;
    let before = h.form_rect(form).unwrap();
    let status = h.widget_rect(h.app().status).unwrap();
    let grip = Point::new(status.right() - 5, status.bottom() - 5);
    h.drag(grip, grip + Point::new(-40, -30));
    let after = h.form_rect(form).unwrap();
    assert_eq!(after.width, before.width - 40);
    assert_eq!(after.height, before.height - 30);
}

/// A toolbar with one dark-navy glyph button that is disabled.
struct DisabledImage {
    bar: Handle<ToolBar<()>>,
}

impl Application for DisabledImage {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut images = ImageList::new(16, 16);
        let mut rgba = vec![0u8; 16 * 16 * 4];
        for pixel in rgba.chunks_mut(4) {
            pixel.copy_from_slice(&[0x00, 0x00, 0x80, 0xff]);
        }
        images.add(&Image::from_rgba(16, 16, rgba).expect("a 16×16 image"));
        let mut form = ui.form().caption("Disabled").position(4, 4).size(120, 60);
        let bar = form.add(
            ToolBar::new()
                .with_images(images)
                .button(ToolButton::new("One").image(0).enabled(false)),
        );
        DisabledImage { bar }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// A disabled image button is embossed in the scheme's highlight and shadow, not drawn in its
/// own colour (comctl32's `TOOLBAR_DrawMasked`, as Win2000 draws it).
#[test]
fn disabled_images_emboss_in_classic() {
    let mut h = Harness::<DisabledImage>::new(140, 90).expect("a GPU adapter");
    h.ui().set_scheme(Scheme::windows_classic());
    let image = h.render();
    let rect = h.widget_rect(h.app().bar).unwrap();
    let (mut glyph, mut highlight, mut shadow) = (0, 0, 0);
    for y in rect.y..rect.bottom() {
        for x in rect.x..rect.right() {
            let [r, g, b, _] = image.pixel(x as u32, y as u32);
            match (r, g, b) {
                (0x00, 0x00, 0x80) => glyph += 1,
                (0xff, 0xff, 0xff) => highlight += 1,
                (0x80, 0x80, 0x80) => shadow += 1,
                _ => {}
            }
        }
    }
    assert_eq!(
        glyph, 0,
        "the disabled glyph is not drawn in its own colour"
    );
    assert!(
        highlight > 100 && shadow > 100,
        "the emboss uses the highlight ({highlight}) and shadow ({shadow})"
    );
}

/// A status bar with a clickable link panel and a hidden panel between fixed panels.
struct LinkBar {
    status: Handle<StatusBar<Msg>>,
    log: Vec<Msg>,
}

impl Application for LinkBar {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui.form().caption("Links").position(4, 4).size(300, 80);
        let status = form.add(
            StatusBar::new()
                .on_panel_click(Msg::Panel)
                .panel(StatusPanel::new("Done").width(100))
                .panel(StatusPanel::new("Hidden").width(90).visible(false))
                .panel(StatusPanel::new("Open Report").width(110).link(true))
                .panel(StatusPanel::new("Right").width(80)),
        );
        LinkBar {
            status,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

#[test]
fn status_bar_link_panels_are_clickable_and_hidden_panels_take_no_space() {
    let mut h = Harness::<LinkBar>::new(320, 120).expect("a GPU adapter");
    let status = h.app().status;
    let rect = h.widget_rect(status).unwrap();
    // First panel 0..100, hidden panel skipped, link panel 102..210 (fixed minus gap),
    // last fixed panel stretches from 212 to the end.
    let link_point = Point::new(rect.x + 150, rect.y + 12);
    h.pointer_move(link_point);
    assert_eq!(h.cursor(), bevel::Cursor::Hand);
    h.click(link_point);
    assert_eq!(h.app().log, [Msg::Panel(2)]);
    // The hidden panel's old position now belongs to the link panel; no extra gap shows.
    h.click(Point::new(rect.x + 80, rect.y + 12));
    assert_eq!(
        h.app().log,
        [Msg::Panel(2)],
        "hidden panel is not clickable"
    );
    // The plain panel on the right does not emit a click.
    h.click(Point::new(rect.right() - 20, rect.y + 12));
    assert_eq!(h.app().log, [Msg::Panel(2)]);
}
struct SwapImages {
    bar: Handle<ToolBar<()>>,
}

fn solid_images(rgba: [u8; 4]) -> ImageList {
    let mut images = ImageList::new(16, 16);
    let pixels = rgba.repeat(16 * 16);
    images.add(&Image::from_rgba(16, 16, pixels).expect("a 16×16 image"));
    images
}

impl Application for SwapImages {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui
            .form()
            .caption("Swap Images")
            .position(4, 4)
            .size(120, 60);
        let bar = form.add(
            ToolBar::new()
                .with_images(solid_images([0xc0, 0x00, 0x00, 0xff]))
                .button(ToolButton::new("One").image(0)),
        );
        SwapImages { bar }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn set_images_replaces_toolbar_icons_in_place() {
    let mut h = Harness::<SwapImages>::new(160, 100).expect("a GPU adapter");
    let bar = h.app().bar;
    let rect = h.widget_rect(bar).expect("toolbar visible");
    let count = |image: &bevel::testing::Screenshot, rgb: [u8; 3]| -> usize {
        let mut total = 0;
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                let pixel = image.pixel(x as u32, y as u32);
                if pixel[..3] == rgb {
                    total += 1;
                }
            }
        }
        total
    };
    let first = h.render();
    assert!(count(&first, [0xc0, 0x00, 0x00]) > 0, "first icon paints");
    h.ui()[bar].set_images(solid_images([0x00, 0xc0, 0x00, 0xff]));
    let second = h.render();
    assert_eq!(count(&second, [0xc0, 0x00, 0x00]), 0, "old icon is gone");
    assert!(count(&second, [0x00, 0xc0, 0x00]) > 0, "new icon paints");
}
