//! Menu bars and popup menus: the mouse (click, press-drag-release, hover with the submenu
//! delay), the keyboard (Alt, F10, Alt+letter, arrows, Esc, shortcuts) and context menus.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Edit, FormId, Key, Menu, MenuItem, Modifiers, Point, Shortcut, Ui,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    New,
    Open,
    Recent(u8),
    Exit,
    StatusBar,
    Large,
    Small,
    About,
    ContextMenu(Point),
    Refresh,
    Paste,
}

struct Notes {
    form: FormId,
    log: Vec<Msg>,
    status_bar: bool,
}

fn menu_bar(status_bar: bool) -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .on_click(Msg::New)
                        .with_shortcut(Shortcut::ctrl('n')),
                )
                .item(
                    MenuItem::new("&Open...")
                        .on_click(Msg::Open)
                        .with_shortcut(Shortcut::ctrl('o')),
                )
                .item(MenuItem::new("&Print...").enabled(false))
                .separator()
                .submenu(
                    "&Recent Files",
                    Menu::new()
                        .item(MenuItem::new("&1 notes.txt").on_click(Msg::Recent(1)))
                        .item(MenuItem::new("&2 todo.txt").on_click(Msg::Recent(2))),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Status Bar")
                        .on_click(Msg::StatusBar)
                        .checked(status_bar),
                )
                .separator()
                .item(
                    MenuItem::new("&Large Icons")
                        .on_click(Msg::Large)
                        .radio(true)
                        .checked(true),
                )
                .item(
                    MenuItem::new("S&mall Icons")
                        .on_click(Msg::Small)
                        .radio(true),
                ),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About").on_click(Msg::About)),
        )
}

impl Application for Notes {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Notes")
            .position(4, 4)
            .size(300, 200)
            .menu(menu_bar(true))
            .on_context_menu(Msg::ContextMenu);
        form.add(Edit::new("text").bounds(8, 8, 150, 21));
        let form = form.id();
        Notes {
            form,
            log: Vec::new(),
            status_bar: true,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match &message {
            Msg::StatusBar => {
                self.status_bar = !self.status_bar;
                if let Some(menu) = ui.menu_mut(self.form) {
                    menu.items_mut()[1]
                        .submenu_mut()
                        .expect("View is a submenu")
                        .items_mut()[0]
                        .set_checked(self.status_bar);
                }
            }
            Msg::ContextMenu(point) => {
                let menu = Menu::new()
                    .item(
                        MenuItem::new("&Refresh")
                            .on_click(Msg::Refresh)
                            .default(true),
                    )
                    .separator()
                    .item(MenuItem::new("&Paste").on_click(Msg::Paste))
                    .item(MenuItem::new("Paste &Shortcut").enabled(false));
                ui.popup_menu(self.form, menu, *point);
            }
            _ => {}
        }
        self.log.push(message);
    }
}

fn harness() -> Harness<Notes> {
    Harness::new(400, 300).expect("a GPU adapter")
}

fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::NONE
    }
}

/// The form's frame is 4 px and its caption 19, so the bar starts at y = 4 + 4 + 19.
const BAR_Y: i32 = 27;
const FILE: Point = Point::new(14, BAR_Y + 9);
const VIEW: Point = Point::new(44, BAR_Y + 9);

#[test]
fn clicking_a_bar_item_opens_its_menu_and_an_item_runs_it() {
    let mut h = harness();
    h.click(FILE);
    h.assert_snapshot("menu_file");
    // "Open..." is the second item: border 3 + 17 + half of 17.
    h.click(Point::new(40, BAR_Y + 19 + 3 + 17 + 8));
    assert_eq!(h.app().log, [Msg::Open]);
    assert!(!h.ui().has_popup());
}

#[test]
fn press_drag_release_chooses_an_item() {
    let mut h = harness();
    h.pointer_move(FILE);
    h.pointer_down();
    h.pointer_move(Point::new(40, BAR_Y + 19 + 3 + 8));
    h.pointer_up();
    assert_eq!(h.app().log, [Msg::New]);
}

#[test]
fn a_click_outside_closes_the_menu_and_goes_nowhere() {
    let mut h = harness();
    h.click(FILE);
    assert!(h.ui().has_popup());
    h.click(Point::new(250, 200));
    assert!(!h.ui().has_popup());
    assert!(h.app().log.is_empty());
}

#[test]
fn disabled_items_and_separators_do_nothing() {
    let mut h = harness();
    h.click(FILE);
    h.click(Point::new(40, BAR_Y + 19 + 3 + 34 + 8)); // Print...
    assert!(h.ui().has_popup(), "a disabled item keeps the menu open");
    h.click(Point::new(40, BAR_Y + 19 + 3 + 51 + 4)); // the separator
    assert!(h.ui().has_popup());
    assert!(h.app().log.is_empty());
}

#[test]
fn hovering_a_submenu_opens_it_after_the_delay() {
    let mut h = harness();
    h.click(FILE);
    let recent = Point::new(40, BAR_Y + 19 + 3 + 60 + 8);
    h.pointer_move(recent);
    h.run_timers();
    h.assert_snapshot("menu_submenu");
    // Into the submenu and click its second item.
    h.pointer_move(Point::new(180, recent.y));
    h.click(Point::new(180, recent.y + 17));
    assert_eq!(h.app().log, [Msg::Recent(2)]);
}

/// `SPI_GETMENUSHOWDELAY`'s default, the delay before an open submenu closes.
const MENU_SHOW_DELAY: std::time::Duration = std::time::Duration::from_millis(400);

/// The "Recent Files" item (which opens a submenu) and the "Exit" item below it.
fn recent_item() -> Point {
    Point::new(40, BAR_Y + 19 + 3 + 60 + 8)
}
fn exit_item() -> Point {
    Point::new(40, BAR_Y + 19 + 97)
}

#[test]
fn an_open_submenu_survives_the_delay_before_another_item_takes_over() {
    let mut h = harness();
    h.click(FILE);
    let recent = recent_item();
    h.pointer_move(recent);
    h.run_timers();
    assert_eq!(h.ui().popup_count(), 2, "the submenu is open");

    // Heading down to Exit: the submenu stays open for the menu-show delay.
    h.pointer_move(exit_item());
    h.run_timers_after(MENU_SHOW_DELAY - std::time::Duration::from_millis(50));
    assert_eq!(
        h.ui().popup_count(),
        2,
        "the submenu is still open 350 ms after leaving its item"
    );
    h.run_timers_after(std::time::Duration::from_secs(1));
    assert_eq!(
        h.ui().popup_count(),
        1,
        "the submenu closed after the delay"
    );
}

#[test]
fn moving_into_the_submenu_cancels_the_delayed_close() {
    let mut h = harness();
    h.click(FILE);
    let recent = recent_item();
    h.pointer_move(recent);
    h.run_timers();
    h.pointer_move(exit_item());
    h.run_timers_after(std::time::Duration::from_millis(200));

    // Into the submenu: the pending close is cancelled, even long after the delay.
    h.pointer_move(Point::new(180, recent.y + 17));
    h.run_timers_after(std::time::Duration::from_secs(1));
    assert_eq!(
        h.ui().popup_count(),
        2,
        "entering the submenu keeps it open"
    );
    h.click(Point::new(180, recent.y + 17));
    assert_eq!(h.app().log, [Msg::Recent(2)]);
}

#[test]
fn a_diagonal_move_toward_the_submenu_keeps_it_open() {
    let mut h = harness();
    h.click(FILE);
    let recent = recent_item();
    h.pointer_move(recent);
    h.run_timers();
    // The pointer leaves the parent popup for a moment on its way to the submenu, as a
    // diagonal move does.
    h.pointer_move(Point::new(350, 250));
    h.run_timers_after(std::time::Duration::from_millis(200));
    h.pointer_move(Point::new(180, recent.y));
    h.run_timers_after(std::time::Duration::from_secs(1));
    assert_eq!(
        h.ui().popup_count(),
        2,
        "the submenu is still open after the pointer comes back"
    );
}

#[test]
fn moving_along_the_bar_switches_menus() {
    let mut h = harness();
    h.click(FILE);
    h.pointer_move(VIEW);
    h.assert_snapshot("menu_view");
    h.click(Point::new(60, BAR_Y + 19 + 3 + 8)); // Status Bar
    assert_eq!(h.app().log, [Msg::StatusBar]);
    assert!(!h.app().status_bar);
}

#[test]
fn alt_alone_selects_the_bar_and_arrows_move_through_it() {
    let mut h = harness();
    h.press_key(Key::Alt, Modifiers::NONE);
    h.assert_snapshot("menu_bar_selected");
    // Right to View, Down opens it with the first item highlighted, Enter runs it.
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log, [Msg::StatusBar]);
}

#[test]
fn alt_and_a_letter_opens_that_menu_and_letters_choose_items() {
    let mut h = harness();
    if bevel::is_macos() {
        // Option+letter types in a focused text box on macOS (é, ñ, ©), so it is not an
        // accelerator there (DESIGN.md §10). Alt alone still selects the bar, and the
        // letter then opens the menu.
        h.press_key(Key::Char('f'), alt());
        assert!(!h.ui().has_popup());
        h.press_key(Key::Alt, Modifiers::NONE);
        h.press_key(Key::Char('f'), Modifiers::NONE);
    } else {
        h.press_key(Key::Char('f'), alt());
    }
    assert!(h.ui().has_popup());
    h.assert_snapshot("menu_file_keyboard");
    // R opens Recent Files, 2 runs its second item.
    h.press_key(Key::Char('r'), Modifiers::NONE);
    h.press_key(Key::Char('2'), Modifiers::NONE);
    assert_eq!(h.app().log, [Msg::Recent(2)]);
}

#[test]
fn escape_closes_one_level_at_a_time() {
    let mut h = harness();
    h.press_key(Key::F(10), Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE); // File opens.
    assert!(h.ui().has_popup());
    h.press_key(Key::Escape, Modifiers::NONE); // Back to the selected bar.
    assert!(!h.ui().has_popup());
    // Still in menu mode: Down opens File again.
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(h.ui().has_popup());
    h.press_key(Key::Escape, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    // Out of menu mode: the edit box gets typing again.
    h.type_text("x");
    assert!(h.app().log.is_empty());
}

#[test]
fn shortcuts_run_items_without_opening_the_menu() {
    let mut h = harness();
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    h.press_key(Key::Char('o'), ctrl);
    assert_eq!(h.app().log, [Msg::Open]);
    assert!(!h.ui().has_popup());
}

#[test]
fn right_click_shows_the_context_menu() {
    let mut h = harness();
    h.right_click(Point::new(150, 150));
    assert!(matches!(h.app().log[..], [Msg::ContextMenu(_)]));
    h.assert_snapshot("menu_context");
    // Right-releasing over an item chooses it too.
    h.right_click(Point::new(170, 150 + 3 + 17 + 9 + 8)); // Paste
    assert_eq!(h.app().log[1..], [Msg::Paste]);
}

#[test]
fn control_left_click_opens_the_context_menu_on_macos() {
    let mut h = harness();
    h.set_control_click_context_menu(true);
    h.pointer_move(Point::new(150, 150));
    h.hold(Modifiers::CTRL);
    h.pointer_down();
    // The release still belongs to the right button even if Control is let go first.
    h.hold(Modifiers::NONE);
    h.pointer_up();
    assert!(matches!(h.app().log[..], [Msg::ContextMenu(_)]));
    assert!(h.ui().has_popup());
    h.right_click(Point::new(170, 150 + 3 + 17 + 9 + 8)); // Paste
    assert_eq!(h.app().log[1..], [Msg::Paste]);
}

#[test]
fn control_left_click_is_a_primary_click_off_macos() {
    let mut h = harness();
    h.set_control_click_context_menu(false);
    h.hold(Modifiers::CTRL);
    h.click(Point::new(150, 150));
    h.hold(Modifiers::NONE);
    assert!(!matches!(h.app().log[..], [Msg::ContextMenu(_)]));
    assert!(!h.ui().has_popup());
}

#[test]
fn right_drag_past_the_threshold_does_not_open_the_context_menu() {
    let mut h = harness();
    let start = Point::new(150, 150);
    h.pointer_move(start);
    h.mouse_button(bevel::MouseButton::Right, true);
    h.pointer_move(Point::new(start.x + 24, start.y + 6));
    h.pointer_move(start);
    h.mouse_button(bevel::MouseButton::Right, false);
    assert!(
        !h.app().log.iter().any(|m| matches!(m, Msg::ContextMenu(_))),
        "a right drag is not a context-menu click: {:?}",
        h.app().log
    );
    assert!(!h.ui().has_popup());

    // A small wobble within the drag threshold still opens the context menu.
    h.pointer_move(start);
    h.mouse_button(bevel::MouseButton::Right, true);
    h.pointer_move(Point::new(start.x + 2, start.y + 2));
    h.mouse_button(bevel::MouseButton::Right, false);
    assert!(
        h.app().log.iter().any(|m| matches!(m, Msg::ContextMenu(_))),
        "a sub-threshold move is still a right click: {:?}",
        h.app().log
    );
    assert!(h.ui().has_popup());
}

#[test]
fn shift_f10_shows_the_context_menu_at_the_focused_widget() {
    let mut h = harness();
    h.press_key(Key::F(10), Modifiers::SHIFT);
    // The middle of the edit box, in client coordinates.
    assert_eq!(h.app().log, [Msg::ContextMenu(Point::new(83, 18))]);
    assert!(h.ui().has_popup());
}
