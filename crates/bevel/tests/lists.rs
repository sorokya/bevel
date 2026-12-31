//! Scroll bars, list boxes and combo boxes: their look in both schemes, the mouse (rows,
//! arrows, the thumb, the wheel, the dropdown) and the keyboard.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, ComboBox, ComboStyle, Handle, Key, Label, ListBox, Modifiers, Point, Rect, Scheme,
    ScrollBar, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Fruit(Option<usize>),
    Opened(usize),
    Scrolled(i32),
    Size(Option<usize>),
    Name(String),
    Big(Option<usize>),
}

const FRUIT: [&str; 12] = [
    "Apple",
    "Apricot",
    "Banana",
    "Blueberry",
    "Cherry",
    "Date",
    "Fig",
    "Grape",
    "Kiwi",
    "Lemon",
    "Mango",
    "Orange",
];

struct Lists {
    log: Vec<Msg>,
    fruit: Handle<ListBox<Msg>>,
    multi: Handle<ListBox<Msg>>,
    bar: Handle<ScrollBar<Msg>>,
    size: Handle<ComboBox<Msg>>,
    name: Handle<ComboBox<Msg>>,
    big: Handle<ListBox<Msg>>,
}

impl Application for Lists {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Lists").position(4, 4).size(392, 252);
        form.add(Label::new("&Fruit:").bounds(8, 8, 60, 13));
        let fruit = form.add(
            ListBox::new()
                .items(FRUIT)
                .with_selected(2)
                .on_change(Msg::Fruit)
                .on_double_click(Msg::Opened)
                .bounds(8, 24, 100, 95),
        );
        let multi = form.add(
            ListBox::new()
                .items(["One", "Two", "Three", "Four"])
                .multi_select(true)
                .bounds(8, 128, 100, 56),
        );
        let bar = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .position(40)
                .on_change(Msg::Scrolled)
                .bounds(8, 196, 160, 16),
        );
        form.add(
            ScrollBar::vertical()
                .enabled(false)
                .bounds(176, 128, 16, 84),
        );
        form.add(Label::new("&Size:").bounds(120, 8, 60, 13));
        let size = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items([
                    "8", "9", "10", "11", "12", "14", "16", "18", "20", "22", "24",
                ])
                .with_selected(2)
                .on_change(Msg::Size)
                .bounds(120, 24, 80, 21),
        );
        form.add(Label::new("&Name:").bounds(210, 8, 60, 13));
        let name = form.add(
            ComboBox::new()
                .items(["Arial", "Courier", "MS Sans Serif", "Times"])
                .on_text(Msg::Name)
                .bounds(210, 24, 140, 21),
        );
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Disabled"])
                .with_selected(0)
                .enabled(false)
                .bounds(120, 56, 80, 21),
        );
        let big = form.add(
            ListBox::new()
                .virtual_rows(100_000, |row| format!("Row {row}"))
                .on_change(Msg::Big)
                .bounds(210, 56, 140, 95),
        );
        Lists {
            log: Vec::new(),
            fruit,
            multi,
            bar,
            size,
            name,
            big,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Lists> {
    Harness::new(400, 300).expect("a GPU adapter")
}

fn rect<W: bevel::Widget<Msg>>(h: &Harness<Lists>, widget: Handle<W>) -> Rect {
    h.widget_rect(widget).expect("shown")
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    }
}

#[test]
fn renders_in_both_schemes() {
    let mut h = harness();
    h.assert_snapshot("lists_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("lists_classic");
}

#[test]
fn clicking_a_row_selects_it_and_double_click_opens() {
    let mut h = harness();
    let r = rect(&h, h.app().fruit);
    // Rows are 13 px, starting inside the 2 px border.
    h.click(Point::new(r.x + 20, r.y + 2 + 13 * 4 + 6));
    assert_eq!(h.app().log, [Msg::Fruit(Some(4))]);
    h.double_click(Point::new(r.x + 20, r.y + 2 + 13 + 6));
    assert_eq!(h.app().log[1..], [Msg::Fruit(Some(1)), Msg::Opened(1)]);
}

#[test]
fn keys_and_letters_move_the_selection() {
    let mut h = harness();
    let fruit = h.app().fruit;
    h.focus_widget(fruit);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selected(), Some(3));
    h.type_text("c");
    assert_eq!(h.ui()[fruit].selected(), Some(4), "Cherry");
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[fruit].selected(), Some(11));
    assert!(h.ui()[fruit].top_row() > 0, "scrolled to the last row");
    h.assert_snapshot("list_end_focused");
}

#[test]
fn ctrl_and_shift_clicks_select_several_rows() {
    let mut h = harness();
    let multi = h.app().multi;
    let r = rect(&h, multi);
    let row = |i: i32| Point::new(r.x + 20, r.y + 2 + 13 * i + 6);
    h.click(row(0));
    h.hold_shift(true);
    h.click(row(2));
    h.hold_shift(false);
    assert_eq!(h.ui()[multi].selected_rows(), [0, 1, 2]);
    h.focus_widget(multi);
    h.press_key(Key::Space, ctrl());
    assert_eq!(
        h.ui()[multi].selected_rows(),
        [0, 1],
        "Ctrl+Space toggles the caret row"
    );
}

#[test]
fn the_wheel_scrolls_the_list_under_the_pointer() {
    let mut h = harness();
    let fruit = h.app().fruit;
    let r = rect(&h, fruit);
    h.wheel(Point::new(r.x + 20, r.y + 20), -1);
    assert_eq!(h.ui()[fruit].top_row(), 3, "a notch is 3 rows");
    h.wheel(Point::new(r.x + 20, r.y + 20), 5);
    assert_eq!(h.ui()[fruit].top_row(), 0);
    assert!(
        h.app().log.is_empty(),
        "scrolling doesn't change the selection"
    );
}

#[test]
fn scroll_bar_arrows_track_and_thumb() {
    let mut h = harness();
    let bar = h.app().bar;
    let r = rect(&h, bar);
    h.click(Point::new(r.right() - 8, r.y + 8));
    assert_eq!(h.ui()[bar].get_position(), 41);
    h.click(Point::new(r.x + 8, r.y + 8));
    h.click(Point::new(r.x + 8, r.y + 8));
    assert_eq!(h.ui()[bar].get_position(), 39);
    // A click on the track before the thumb pages back by the page (20).
    h.click(Point::new(r.x + 20, r.y + 8));
    assert_eq!(h.ui()[bar].get_position(), 19);
    // Drag the thumb past the right end (within 32 px: farther, it would snap back).
    let thumb_x = r.x + 16 + (128 - 25) * 19 / 80 + 5;
    h.drag(
        Point::new(thumb_x, r.y + 8),
        Point::new(r.right() + 20, r.y + 8),
    );
    assert_eq!(h.ui()[bar].get_position(), 80);
    // Held down, an arrow repeats.
    h.pointer_move(Point::new(r.x + 8, r.y + 8));
    h.pointer_down();
    for _ in 0..3 {
        h.run_timers();
    }
    h.pointer_up();
    assert_eq!(
        h.ui()[bar].get_position(),
        76,
        "one click and three repeats"
    );
    assert_eq!(h.app().log.last(), Some(&Msg::Scrolled(76)));
}

#[test]
fn a_drop_down_list_opens_picks_and_closes() {
    let mut h = harness();
    let size = h.app().size;
    let r = rect(&h, size);
    h.click(Point::new(r.x + 20, r.y + 10));
    assert!(h.ui()[size].is_dropped_down());
    h.assert_snapshot("combo_open");
    // The list starts right below the box: 1 px border, 13 px rows, "10" at the top.
    h.click(Point::new(r.x + 20, r.bottom() + 1 + 13 + 6));
    assert!(!h.ui()[size].is_dropped_down());
    assert_eq!(h.ui()[size].selected(), Some(3));
    assert_eq!(h.app().log, [Msg::Size(Some(3))]);
}

#[test]
fn a_drop_down_list_from_the_keyboard() {
    let mut h = harness();
    let size = h.app().size;
    h.focus_widget(size);
    h.assert_snapshot("combo_focused");
    // Closed, Down picks the next row at once.
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.app().log, [Msg::Size(Some(3))]);
    // F4 opens; arrows move inside the list; Esc puts the selection back.
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(h.ui()[size].is_dropped_down());
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[size].is_dropped_down());
    assert_eq!(h.ui()[size].selected(), Some(3));
    // Alt+Down opens, Enter picks.
    h.press_key(Key::Down, Modifiers::ALT);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[size].selected(), Some(4));
    assert_eq!(h.app().log[1..], [Msg::Size(Some(4))]);
    // Typing picks by first letter... here digits: "2" finds "20".
    h.type_text("2");
    assert_eq!(h.ui()[size].selected(), Some(8));
}

#[test]
fn an_enter_over_the_open_list_keeps_the_keyboard_pick() {
    let mut h = harness();
    let size = h.app().size;
    let r = rect(&h, size);
    h.focus_widget(size);
    h.press_key(Key::Down, Modifiers::ALT);
    assert!(h.ui()[size].is_dropped_down());
    h.press_key(Key::Down, Modifiers::NONE);
    // The list's window maps under the still pointer, so the backend reports an enter over
    // the row there, not a move. It must not put the highlight back on that row: the row
    // Down chose is what Enter picks (a real mouse move over the list still highlights).
    h.pointer_enter(Point::new(r.x + 20, r.bottom() + 1 + 6));
    assert_eq!(
        h.ui()[size].selected(),
        Some(2),
        "the committed value stays until Enter commits"
    );
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[size].is_dropped_down());
    assert_eq!(h.ui()[size].selected(), Some(3));
    assert_eq!(h.app().log.last(), Some(&Msg::Size(Some(3))));
    // A real move over the list still highlights the row under the pointer; the committed
    // value stays until Enter, and Esc returns to it.
    h.press_key(Key::Down, Modifiers::ALT);
    h.pointer_move(Point::new(r.x + 20, r.bottom() + 1 + 13 * 2 + 6));
    assert_eq!(h.ui()[size].selected(), Some(3));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui()[size].selected(), Some(3));
    h.press_key(Key::Down, Modifiers::ALT);
    h.pointer_move(Point::new(r.x + 20, r.bottom() + 1 + 13 * 2 + 6));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&Msg::Size(Some(5))));
    assert_eq!(h.ui()[size].selected(), Some(5));
}

#[test]
fn a_click_outside_closes_the_list_without_picking() {
    let mut h = harness();
    let size = h.app().size;
    let r = rect(&h, size);
    h.click(Point::new(r.x + 20, r.y + 10));
    h.click(Point::new(380, 280));
    assert!(!h.ui()[size].is_dropped_down());
    assert!(h.app().log.is_empty());
}

#[test]
fn a_drop_down_combo_types_and_picks() {
    let mut h = harness();
    let name = h.app().name;
    h.focus_widget(name);
    h.type_text("Hel");
    assert_eq!(h.ui()[name].text(), "Hel");
    assert_eq!(h.app().log.last(), Some(&Msg::Name("Hel".into())));
    // The button opens the list; picking replaces the text.
    let r = rect(&h, name);
    h.click(Point::new(r.right() - 8, r.y + 10));
    assert!(h.ui()[name].is_dropped_down());
    h.click(Point::new(r.x + 20, r.bottom() + 1 + 13 * 2 + 6));
    assert_eq!(h.ui()[name].text(), "MS Sans Serif");
    assert_eq!(h.ui()[name].selected(), Some(2));
    h.assert_snapshot("combo_edit_picked");
}

/// A two-row combo for the tests of an app syncing the committed value while the list is
/// open (the effect-preview target list in EO Studio).
struct ComboSync {
    combo: Handle<ComboBox<Msg>>,
    log: Vec<Msg>,
}

impl Application for ComboSync {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Combo sync")
            .position(4, 4)
            .size(320, 180);
        let combo = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["On Character", "On NPC"])
                .with_selected(0)
                .on_change(Msg::Size)
                .bounds(8, 8, 160, 21),
        );
        ComboSync {
            combo,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn combo_sync_harness() -> Harness<ComboSync> {
    Harness::new(340, 220).expect("a GPU adapter")
}

fn open_combo_sync_list(h: &mut Harness<ComboSync>) -> Rect {
    let combo = h.app().combo;
    let r = h.widget_rect(combo).expect("combo shown");
    h.click(Point::new(r.x + 20, r.y + 10));
    assert!(h.ui()[combo].is_dropped_down(), "clicking opens the list");
    r
}

fn combo_sync_row(r: Rect, row: usize) -> Point {
    Point::new(r.x + 20, r.bottom() + 1 + row as i32 * 13 + 6)
}

fn app_syncs_combo(h: &mut Harness<ComboSync>) {
    let combo = h.app().combo;
    h.ui()[combo].set_selected(Some(0));
    h.ui()[combo].set_items(["On Character", "On NPC"]);
}

#[test]
fn app_sync_during_an_open_list_keeps_the_mouse_pick() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    let r = open_combo_sync_list(&mut h);
    let row1 = combo_sync_row(r, 1);
    h.pointer_move(row1);
    app_syncs_combo(&mut h);
    // The animation tick also lands while the button is held down.
    h.pointer_down();
    app_syncs_combo(&mut h);
    h.pointer_up();
    assert!(!h.ui()[combo].is_dropped_down());
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.app().log, [Msg::Size(Some(1))]);
}

#[test]
fn app_sync_during_an_open_list_keeps_the_keyboard_pick() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    h.focus_widget(combo);
    h.press_key(Key::F(4), Modifiers::NONE);
    assert!(h.ui()[combo].is_dropped_down());
    h.press_key(Key::Down, Modifiers::NONE);
    app_syncs_combo(&mut h);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[combo].is_dropped_down());
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.app().log, [Msg::Size(Some(1))]);
}

#[test]
fn escape_restores_the_committed_value_after_hovering() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    let r = open_combo_sync_list(&mut h);
    h.pointer_move(combo_sync_row(r, 1));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[combo].is_dropped_down());
    assert_eq!(h.ui()[combo].selected(), Some(0));
    assert!(h.app().log.is_empty());
}

#[test]
fn app_select_while_open_survives_escape() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    let r = open_combo_sync_list(&mut h);
    h.pointer_move(combo_sync_row(r, 1));
    h.ui()[combo].set_selected(Some(1));
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.ui()[combo].text(), "On NPC");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[combo].is_dropped_down());
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.ui()[combo].text(), "On NPC");
    assert!(h.app().log.is_empty());
}

#[test]
fn app_select_while_open_does_not_move_the_highlight() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    let r = open_combo_sync_list(&mut h);
    h.pointer_move(combo_sync_row(r, 1));
    // The app picks the first row while the pointer is over the second: the highlight
    // stays on the pointer's row and Enter picks it.
    h.ui()[combo].set_selected(Some(0));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.app().log, [Msg::Size(Some(1))]);
}

#[test]
fn changed_items_keep_the_highlight_when_the_row_still_exists() {
    let mut h = combo_sync_harness();
    let combo = h.app().combo;
    let r = open_combo_sync_list(&mut h);
    h.pointer_move(combo_sync_row(r, 1));
    h.ui()[combo].set_items(["Zero", "One", "Two"]);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[combo].selected(), Some(1));
    assert_eq!(h.ui()[combo].text(), "One");
    assert_eq!(h.app().log, [Msg::Size(Some(1))]);
}

#[test]
fn a_hundred_thousand_rows_scroll_at_once() {
    let mut h = harness();
    let big = h.app().big;
    h.focus_widget(big);
    let start = std::time::Instant::now();
    h.press_key(Key::End, Modifiers::NONE);
    for _ in 0..20 {
        h.press_key(Key::PageUp, Modifiers::NONE);
    }
    let elapsed = start.elapsed();
    assert_eq!(h.ui()[big].selected(), Some(99_999 - 6 - 19 * 6));
    assert!(elapsed.as_millis() < 2000, "took {elapsed:?}");
    h.assert_snapshot("list_virtual");
}
