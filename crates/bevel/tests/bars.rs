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
}

struct Bars {
    log: Vec<Msg>,
    form: FormId,
    raised: Handle<ToolBar<Msg>>,
    flat: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar>,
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
                .images(images.clone())
                .button(ToolButton::new("Back").image(BACK).on_click(|| Msg::Back))
                .button(ToolButton::new("Forward").image(FORWARD).enabled(false))
                .button(ToolButton::new("Up").image(UP))
                .button(ToolButton::separator())
                .button(ToolButton::new("Cut").image(CUT).on_click(|| Msg::Cut))
                .button(ToolButton::new("Copy").image(COPY).on_click(|| Msg::Copy))
                .button(ToolButton::new("Paste").image(PASTE).enabled(false))
                .button(ToolButton::new("Delete").image(DELETE))
                .button(ToolButton::separator())
                .button(
                    ToolButton::check("Left")
                        .image(PROPERTIES)
                        .grouped(true)
                        .down(true)
                        .on_click(|| Msg::Align(0)),
                )
                .button(
                    ToolButton::check("Right")
                        .image(FOLDER)
                        .grouped(true)
                        .on_click(|| Msg::Align(1)),
                )
                .button(ToolButton::separator())
                .button(ToolButton::drop_down("Views", views.clone()).image(VIEWS)),
        );
        let flat = form.add(
            ToolBar::new()
                .flat(true)
                .list(true)
                .show_captions(true)
                .images(images.clone())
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
                .images(images)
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
