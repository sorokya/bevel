//! Caption icons and the window system menu: icon geometry, opening from the icon, Alt+Space
//! and a caption right-click, item enable states and the Close/Maximize commands.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BorderStyle, Font, FormId, Image, Key, Modifiers, Point, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Close,
}

fn icon() -> Image {
    let mut rgba = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let edge = x == 0 || y == 0 || x == 15 || y == 15;
            let color = if edge {
                [0x20, 0x20, 0x20, 0xff]
            } else if x < 4 && y < 4 {
                [0xff, 0xff, 0xff, 0xff]
            } else {
                [0x2a, 0x5f, 0xa8, 0xff]
            };
            rgba.extend_from_slice(&color);
        }
    }
    Image::from_rgba(16, 16, rgba).unwrap()
}

struct IconApp {
    form: FormId,
    log: Vec<Msg>,
}

impl Application for IconApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("System Menu")
            .icon(icon())
            .position(10, 10)
            .size(320, 220)
            .on_close(Msg::Close);
        form.add(bevel::Label::new("Icon and system menu").bounds(8, 8, 200, 13));
        IconApp {
            form: form.id(),
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

struct DialogApp {
    form: FormId,
}

impl Application for DialogApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Dialog")
            .icon(icon())
            .border(BorderStyle::Dialog)
            .position(10, 10)
            .size(260, 120);
        form.add(bevel::Label::new("No caption icon").bounds(8, 8, 160, 13));
        DialogApp { form: form.id() }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

/// A sizeable window whose style bits clear `WS_MINIMIZEBOX`.
struct StylesApp {
    form: FormId,
}

impl Application for StylesApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("No minimize box")
            .icon(icon())
            .caption_buttons(true, false, true, false)
            .position(10, 10)
            .size(320, 220);
        form.add(bevel::Label::new("Style bits").bounds(8, 8, 160, 13));
        StylesApp { form: form.id() }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<IconApp> {
    Harness::new(400, 300).expect("a GPU adapter (or a software one)")
}

/// `(caption, enabled)` for the open system menu's items, separators removed.
fn items(h: &Harness<IconApp>) -> Vec<(String, bool)> {
    h.menu_items()
        .into_iter()
        .filter(|(caption, _)| !caption.is_empty())
        .collect()
}

fn expected(state: &str) -> Vec<(&'static str, bool)> {
    match state {
        "normal" => vec![
            ("&Restore", false),
            ("&Move", true),
            ("&Size", true),
            ("Mi&nimize", true),
            ("Ma&ximize", true),
            ("&Close", true),
        ],
        "maximized" => vec![
            ("&Restore", true),
            ("&Move", false),
            ("&Size", false),
            ("Mi&nimize", true),
            ("Ma&ximize", false),
            ("&Close", true),
        ],
        _ => vec![
            ("&Restore", true),
            ("&Move", false),
            ("&Size", false),
            ("Mi&nimize", false),
            ("Ma&ximize", true),
            ("&Close", true),
        ],
    }
}

fn assert_items(h: &Harness<IconApp>, state: &str) {
    let open: Vec<(String, bool)> = items(h);
    let want: Vec<(String, bool)> = expected(state)
        .into_iter()
        .map(|(caption, enabled)| (caption.to_owned(), enabled))
        .collect();
    assert_eq!(open, want, "system menu items in the {state} state");
}

#[test]
fn clicking_the_icon_opens_the_system_menu_below_it() {
    let mut h = harness();
    h.click(Point::new(18, 17));
    assert!(h.ui().has_popup());
    assert_items(&h, "normal");
    h.assert_snapshot("system_menu_classic");
}

#[test]
fn alt_space_opens_the_system_menu() {
    let mut h = harness();
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    h.press_key(Key::Space, alt);
    assert!(h.ui().has_popup());
    assert_items(&h, "normal");
}

#[test]
fn right_clicking_the_caption_opens_the_system_menu_at_the_pointer() {
    let mut h = harness();
    h.right_click(Point::new(150, 15));
    assert!(h.ui().has_popup());
    assert_items(&h, "normal");
}

#[test]
fn the_item_states_follow_the_window_state() {
    let mut h = harness();
    h.click(Point::new(18, 17));
    // Home selects Restore, then Down four times reaches Maximize.
    h.press_key(Key::Home, Modifiers::NONE);
    for _ in 0..4 {
        h.press_key(Key::Down, Modifiers::NONE);
    }
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.form_state(h.app().form), Some("maximized"));
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    h.press_key(Key::Space, alt);
    assert_items(&h, "maximized");

    // Restore through the menu, then minimize from the normal menu.
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.form_state(h.app().form), Some("normal"));
    h.click(Point::new(18, 17));
    h.press_key(Key::Home, Modifiers::NONE);
    for _ in 0..3 {
        h.press_key(Key::Down, Modifiers::NONE);
    }
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.form_state(h.app().form), Some("minimized"));
    // The minimized window sits in the bottom-left icon row; its caption icon still opens
    // the state menu.
    h.click(Point::new(16, 285));
    assert_items(&h, "minimized");
    assert_items(&h, "minimized");
}

#[test]
fn close_through_the_menu_requests_a_close() {
    let mut h = harness();
    h.click(Point::new(18, 17));
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [Msg::Close]);
}

#[test]
fn double_clicking_the_icon_closes_the_window() {
    let mut h = harness();
    h.pointer_move(Point::new(18, 17));
    h.pointer_down();
    h.pointer_up();
    h.pointer_down();
    h.pointer_up();
    assert_eq!(h.app().log, [Msg::Close]);
}

#[test]
fn a_dialog_frame_has_no_caption_icon() {
    let mut h = Harness::<DialogApp>::new(400, 300).expect("a GPU adapter");
    // Where the icon cell would be on a sizeable frame (outer x 10 + 3 px border + 2).
    h.click(Point::new(18, 17));
    assert!(!h.ui().has_popup());
    let form = h.app().form;
    assert_eq!(h.form_state(form), Some("normal"));
    // A right-click on the dialog caption still opens its (Move/Close) window menu.
    h.right_click(Point::new(120, 20));
    let open = h.menu_items();
    let captions: Vec<(&str, bool)> = open
        .iter()
        .filter(|(caption, _)| !caption.is_empty())
        .map(|(caption, enabled)| (caption.as_str(), *enabled))
        .collect();
    assert_eq!(
        captions,
        [
            ("&Restore", false),
            ("&Move", true),
            ("&Size", false),
            ("Mi&nimize", false),
            ("Ma&ximize", false),
            ("&Close", true),
        ]
    );
}

#[test]
fn style_bits_gray_out_unavailable_commands() {
    let mut h = Harness::<StylesApp>::new(400, 300).expect("a GPU adapter");
    assert_eq!(h.form_state(h.app().form), Some("normal"));
    h.click(Point::new(18, 17));
    let open = h.menu_items();
    let minimized = open
        .iter()
        .find(|(caption, _)| caption == "Mi&nimize")
        .map(|(_, enabled)| *enabled);
    let maximized = open
        .iter()
        .find(|(caption, _)| caption == "Ma&ximize")
        .map(|(_, enabled)| *enabled);
    assert_eq!(minimized, Some(false));
    assert_eq!(maximized, Some(true));
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn luna_and_vista_draw_the_system_menu() {
    let mut h = harness();
    h.ui()
        .set_theme(bevel::Theme::try_xp().expect("the embedded XP theme loads"));
    h.click(Point::new(18, 17));
    h.assert_snapshot("system_menu_xp");
    h.press_key(Key::Escape, Modifiers::NONE);

    h.ui()
        .set_theme(bevel::Theme::try_vista().expect("the embedded Vista theme loads"));
    // The Vista frame is 9 px wide: the icon cell starts at x 10 + 11.
    h.click(Point::new(29, 22));
    h.assert_snapshot("system_menu_vista");
}

fn taskbar_icon() -> Image {
    let mut rgba = Vec::with_capacity(256 * 256 * 4);
    for y in 0..256 {
        for x in 0..256 {
            let color = if x < 8 || y < 8 || x >= 248 || y >= 248 {
                [0x20, 0x20, 0x20, 0xff]
            } else {
                [0x2a, 0x5f, 0xa8, 0xff]
            };
            rgba.extend_from_slice(&color);
        }
    }
    Image::from_rgba(256, 256, rgba).unwrap()
}

struct TaskbarIconApp;

impl Application for TaskbarIconApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Taskbar Icon")
            .icon(icon())
            .taskbar_icon(taskbar_icon())
            .position(10, 10)
            .size(320, 220);
        form.add(bevel::Label::new("Caption and taskbar icons").bounds(8, 8, 200, 13));
        TaskbarIconApp
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

#[test]
fn taskbar_icon_keeps_the_caption_icon_and_system_menu() {
    let mut h = Harness::<TaskbarIconApp>::new(400, 300).expect("a GPU adapter");
    h.click(Point::new(18, 17));
    assert!(h.ui().has_popup());
    let captions: Vec<String> = h
        .menu_items()
        .into_iter()
        .filter(|(caption, _)| !caption.is_empty())
        .map(|(caption, _)| caption)
        .collect();
    assert!(captions.contains(&"&Close".to_owned()), "{captions:?}");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui().has_popup());
}
