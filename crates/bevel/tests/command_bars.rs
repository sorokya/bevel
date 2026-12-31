//! The opt-in flat command-bar style: an open flat menu with icons, checks and disabled
//! items in Classic, XP and Vista, at 1× and 2×, and a flat toolbar's hot, pressed and
//! checked states.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(any(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Application, CommandBarStyle, Font, Image, ImageList, Key, Menu, MenuItem, Modifiers, Point,
    Shortcut, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

fn menu_images() -> ImageList {
    let mut list = ImageList::new(16, 16);
    for (body, mark) in [
        (bevel::Color::rgb(0xffffff), bevel::Color::rgb(0x0a246a)),
        (bevel::Color::rgb(0xfff1a8), bevel::Color::rgb(0x8a6d00)),
        (bevel::Color::rgb(0xcfe0ff), bevel::Color::rgb(0x0046a8)),
        (bevel::Color::rgb(0xd8f0d0), bevel::Color::rgb(0x006000)),
    ] {
        let mut rgba = vec![0u8; 16 * 16 * 4];
        for y in 2..14 {
            for x in 2..14 {
                let edge = x == 2 || y == 2 || x == 13 || y == 13;
                let pixel = if edge || (x + y) % 5 == 0 { mark } else { body };
                let i = ((y * 16 + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[pixel.r, pixel.g, pixel.b, 0xff]);
            }
        }
        list.add(&Image::from_rgba(16, 16, rgba).expect("a 16×16 image"));
    }
    list
}

fn app_menu() -> Menu<()> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .image(0)
                        .with_shortcut(Shortcut::ctrl('n')),
                )
                .item(
                    MenuItem::new("&Open...")
                        .image(1)
                        .with_shortcut(Shortcut::ctrl('o')),
                )
                .item(MenuItem::new("&Print...").image(2).enabled(false))
                .separator()
                .submenu(
                    "&Recent Files",
                    Menu::new().item(MenuItem::new("&notes.txt").image(0)),
                )
                .item(MenuItem::new("E&xit")),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Toolbar").image(0).checked(true))
                .item(MenuItem::new("&Status Bar").checked(true))
                .separator()
                .item(MenuItem::new("&Large Icons").radio(true).checked(true))
                .item(MenuItem::new("S&mall Icons").radio(true)),
        )
        .submenu(
            "&Build",
            Menu::new()
                .item(
                    MenuItem::new("&Build Solution")
                        .image(3)
                        .default(true)
                        .with_shortcut(Shortcut::new(
                            Key::Char('b'),
                            Modifiers {
                                ctrl: true,
                                shift: true,
                                ..Modifiers::NONE
                            },
                        )),
                )
                .item(
                    MenuItem::new("&Start")
                        .image(3)
                        .with_shortcut(Shortcut::key(Key::F(5))),
                )
                .separator()
                .item(
                    MenuItem::new("&Find...")
                        .image(2)
                        .with_shortcut(Shortcut::ctrl('f')),
                ),
        )
}

struct FlatMenu;

impl Application for FlatMenu {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        ui.set_menu_images(menu_images());
        let mut form = ui
            .form()
            .caption("Flat command bars")
            .position(4, 4)
            .size(300, 200)
            .menu(app_menu());
        form.add(bevel::Edit::new("text").bounds(8, 8, 120, 21));
        FlatMenu
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[cfg(feature = "theme-xp")]
struct XpFlatMenu;

#[cfg(feature = "theme-xp")]
impl Application for XpFlatMenu {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf"
            ))
            .expect("the XP strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf"
            ))
            .expect("the caption strike is valid"),
        );
        ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        ui.set_menu_images(menu_images());
        let mut form = ui
            .form()
            .caption("Luna flat command bars")
            .position(4, 4)
            .size(300, 200)
            .menu(app_menu());
        form.add(bevel::Edit::new("text").bounds(8, 8, 120, 21));
        XpFlatMenu
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[cfg(feature = "theme-vista")]
struct VistaFlatMenu;

#[cfg(feature = "theme-vista")]
impl Application for VistaFlatMenu {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf"
            ))
            .expect("the Vista UI strike is valid"),
        );
        ui.set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf"
            ))
            .expect("the Vista strike is valid"),
        );
        ui.set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(include_bytes!(
                "../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf"
            ))
            .expect("the caption strike is valid"),
        );
        ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        ui.set_menu_images(menu_images());
        let mut form = ui
            .form()
            .caption("Aero flat command bars")
            .position(4, 4)
            .size(300, 200)
            .menu(app_menu());
        form.add(bevel::Edit::new("text").bounds(8, 8, 120, 21));
        VistaFlatMenu
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn flat_menu() -> Harness<FlatMenu> {
    Harness::new(360, 260).expect("a GPU adapter")
}

/// The File menu's second item, in the popup's coordinates: the frame is 4 px, the caption
/// 19, the menu bar 19 and the flat popup border 1; items are 22 px.
const FILE_ITEM_2: Point = Point::new(44, 4 + 4 + 19 + 19 + 1 + 22 + 11);

#[test]
fn flat_menu_opens_with_a_hot_item_and_icons() {
    let mut h = flat_menu();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("flat_menu_file");
}

#[test]
fn flat_menu_hover_moves_the_highlight() {
    let mut h = flat_menu();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.pointer_move(FILE_ITEM_2);
    h.assert_snapshot("flat_menu_hover");
}

/// The soft shadow starts below the popup's top edge, so the first rows to its right are
/// the unchanged backdrop, not a hard strip.
fn assert_shadow_starts_below_the_top<A: Application>(h: &mut Harness<A>) {
    let backdrop = h.render();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    let after = h.render();
    let (width, height) = (after.width as i32, after.height as i32);
    // The first widely different row below the title is the popup's top border; the alt-key
    // accelerator underline in the menu bar is only a few pixels wide.
    let top = (30..height)
        .find(|y| {
            (60..width)
                .filter(|x| {
                    after.pixel(*x as u32, *y as u32) != backdrop.pixel(*x as u32, *y as u32)
                })
                .count()
                > 20
        })
        .expect("the open menu differs from the backdrop");
    // On the top border row the rightmost difference is the popup's right edge; the shadow
    // below it starts five pixels down.
    let right = (0..width)
        .rev()
        .find(|x| after.pixel(*x as u32, top as u32) != backdrop.pixel(*x as u32, top as u32))
        .expect("the popup has a right edge");
    for dy in 0..4 {
        for dx in 1..=5 {
            let x = (right + dx) as u32;
            let y = (top + dy) as u32;
            assert_eq!(
                after.pixel(x, y),
                backdrop.pixel(x, y),
                "the shadow starts at the popup top at ({x}, {y})"
            );
        }
    }
}

#[test]
fn flat_menu_shadow_starts_below_the_popup_top() {
    let mut h = flat_menu();
    assert_shadow_starts_below_the_top(&mut h);
}

#[test]
fn flat_menu_shadow_starts_below_the_popup_top_at_two_times() {
    let mut h = Harness::<FlatMenu>::with_scale(360, 260, 2).expect("a GPU adapter");
    assert_shadow_starts_below_the_top(&mut h);
}

#[cfg(feature = "theme-xp")]
#[test]
fn luna_flat_menu_shadow_starts_below_the_popup_top() {
    let mut h = Harness::<XpFlatMenu>::new(360, 260).expect("a GPU adapter");
    assert_shadow_starts_below_the_top(&mut h);
}

#[cfg(feature = "theme-xp")]
#[test]
fn every_luna_scheme_has_the_same_shadow_offset() {
    let theme = Theme::try_xp().expect("the embedded XP theme loads");
    for name in ["Luna Blue", "Luna Olive Green", "Luna Silver"] {
        let mut h = Harness::<XpFlatMenu>::new(360, 260).expect("a GPU adapter");
        h.ui()
            .set_scheme(theme.scheme(name).expect("the Luna scheme").clone());
        assert_shadow_starts_below_the_top(&mut h);
    }
}

#[test]
fn flat_menu_checks_disabled_items_and_radios() {
    let mut h = flat_menu();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("flat_menu_view");
}

#[test]
fn flat_menu_is_drawn_at_two_times() {
    let mut h = Harness::<FlatMenu>::with_scale(360, 260, 2).expect("a GPU adapter");
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("flat_menu_file_2x");
}

#[cfg(feature = "theme-xp")]
#[test]
fn flat_menu_follows_luna() {
    let mut h = Harness::<XpFlatMenu>::new(360, 260).expect("a GPU adapter");
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("xp_flat_menu_file");
}

#[cfg(feature = "theme-xp")]
#[test]
fn flat_menu_follows_the_other_luna_schemes() {
    let theme = Theme::try_xp().expect("the embedded XP theme loads");
    let mut h = Harness::<XpFlatMenu>::new(360, 260).expect("a GPU adapter");
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    for (scheme, snapshot) in [
        ("Luna Olive Green", "xp_flat_menu_olive"),
        ("Luna Silver", "xp_flat_menu_silver"),
    ] {
        h.ui()
            .set_scheme(theme.scheme(scheme).expect("the Luna scheme").clone());
        h.assert_snapshot(snapshot);
    }
}

#[cfg(feature = "theme-vista")]
#[test]
fn flat_menu_follows_vista() {
    let mut h = Harness::<VistaFlatMenu>::new(360, 260).expect("a GPU adapter");
    h.press_key(Key::Alt, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.assert_snapshot("vista_flat_menu_file");
}

#[cfg(feature = "theme-vista")]
#[test]
fn vista_flat_menu_shadow_starts_below_the_popup_top() {
    let mut h = Harness::<VistaFlatMenu>::new(360, 260).expect("a GPU adapter");
    assert_shadow_starts_below_the_top(&mut h);
}

// --- Toolbar -----------------------------------------------------------------------------

struct FlatToolBar {
    bar: bevel::Handle<bevel::ToolBar<()>>,
}

impl Application for FlatToolBar {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        ui.set_command_bar_style(CommandBarStyle::Flat);
        let images = menu_images();
        let mut form = ui
            .form()
            .caption("Flat toolbar")
            .position(4, 4)
            .size(300, 120);
        let bar = form.add(
            bevel::ToolBar::new()
                .flat(true)
                .with_images(images)
                .button(bevel::ToolButton::new("New").image(0).on_click(()))
                .button(bevel::ToolButton::new("Open").image(1).on_click(()))
                .button(bevel::ToolButton::separator())
                .button(
                    bevel::ToolButton::check("Cut")
                        .image(2)
                        .down(true)
                        .on_click(()),
                )
                .button(bevel::ToolButton::check("Copy").image(3).on_click(()))
                .button(
                    bevel::ToolButton::new("Paste")
                        .image(0)
                        .enabled(false)
                        .on_click(()),
                )
                .button(bevel::ToolButton::new("Find").image(2).on_click(())),
        );
        FlatToolBar { bar }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn flat_toolbar() -> Harness<FlatToolBar> {
    Harness::new(340, 180).expect("a GPU adapter")
}

#[test]
fn flat_toolbar_hot_and_checked_buttons() {
    let mut h = flat_toolbar();
    let bar = h.app().bar;
    let rect = h.widget_rect(bar).expect("the toolbar is laid out");
    // Open is the second 23 px button after the 9 px gripper.
    h.pointer_move(Point::new(rect.x + 9 + 23 + 11, rect.y + 15));
    h.assert_snapshot("flat_toolbar_hot");
}

#[test]
fn flat_toolbar_pressed_button() {
    let mut h = flat_toolbar();
    let bar = h.app().bar;
    let rect = h.widget_rect(bar).expect("the toolbar is laid out");
    // Find is after New, Open, a separator (8 px), Cut, Copy and Paste.
    h.pointer_move(Point::new(
        rect.x + 9 + 23 * 2 + 8 + 23 * 3 + 11,
        rect.y + 15,
    ));
    h.pointer_down();
    h.assert_snapshot("flat_toolbar_pressed");
    h.pointer_up();
}
