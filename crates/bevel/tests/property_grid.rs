//! The property grid (the Object Inspector's two-column grid): keyboard and mouse
//! navigation, inline editing and validation, drop-down lists, nested rows, the divider,
//! scrolling, silent setters, accessibility and snapshots in every theme.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Application, Button, CheckState, Color, Font, Handle, Key, Modifiers, Point, Rect, Scheme, Ui,
    Value,
    testing::{Harness, command_modifiers},
};
use bevel::{PropertyGrid, PropertyId, PropertyKind, PropertyRow};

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

// Row ids used by the app and the tests.
const NAME: PropertyId = PropertyId::new(0);
const CAPTION: PropertyId = PropertyId::new(1);
const LEFT: PropertyId = PropertyId::new(2);
const TOP: PropertyId = PropertyId::new(3);
const ENABLED: PropertyId = PropertyId::new(4);
const VISIBLE: PropertyId = PropertyId::new(5);
const ALIGN: PropertyId = PropertyId::new(6);
const COLOR: PropertyId = PropertyId::new(7);
const FONT_ROW: PropertyId = PropertyId::new(8);
const FONT_NAME: PropertyId = PropertyId::new(9);
const FONT_SIZE: PropertyId = PropertyId::new(10);
const FONT_STYLE: PropertyId = PropertyId::new(11);
const COMPONENT: PropertyId = PropertyId::new(12);

const ALIGNMENTS: [&str; 6] = [
    "alNone", "alTop", "alBottom", "alLeft", "alRight", "alClient",
];

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Change(PropertyId, Value),
    Activate(PropertyId),
    Select(PropertyId),
}

struct GridApp {
    grid: Handle<PropertyGrid<Msg>>,
    after: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

fn sample_rows() -> Vec<PropertyRow> {
    vec![
        PropertyRow::text("Name", "Button1").id(NAME),
        PropertyRow::text("Caption", "&OK").id(CAPTION),
        PropertyRow::integer("Left", 16, 0, 1000).id(LEFT),
        PropertyRow::integer("Top", 18, 0, 1000).id(TOP),
        PropertyRow::bool("Enabled", true).id(ENABLED),
        PropertyRow::bool("Visible", false).id(VISIBLE),
        PropertyRow::choice("Align", ALIGNMENTS, 0).id(ALIGN),
        PropertyRow::color("Color", Color::rgb(0xff0000)).id(COLOR),
        PropertyRow::ellipsis("Font", "Tahoma")
            .id(FONT_ROW)
            .expanded(true)
            .child(PropertyRow::text("Name", "Tahoma").id(FONT_NAME))
            .child(PropertyRow::integer("Size", 8, 1, 1638).id(FONT_SIZE))
            .child(PropertyRow::set("Style", ["fsBold"]).id(FONT_STYLE)),
        PropertyRow::read_only("Component", "TButton").id(COMPONENT),
    ]
}

impl Application for GridApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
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
            .caption("Property grid")
            .position(8, 8)
            .size(360, 320);
        let mut widget = PropertyGrid::new()
            .name("Properties")
            .bounds(10, 10, 320, 280);
        for row in sample_rows() {
            widget = widget.row(row);
        }
        let grid = form.add(
            widget
                .on_change(Msg::Change)
                .on_activate(Msg::Activate)
                .on_select(Msg::Select),
        );
        let after = form.add(Button::new("After").bounds(10, 296, 75, 23));
        GridApp {
            grid,
            after,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<GridApp> {
    Harness::new(400, 360).expect("a GPU adapter")
}

fn row_height(h: &mut Harness<GridApp>) -> i32 {
    h.ui().text_size("Ag", false).height + 3
}

fn row_y(h: &mut Harness<GridApp>, rect: Rect, index: i32) -> i32 {
    rect.y + 2 + index * row_height(h) + row_height(h) / 2
}

fn value_x(h: &mut Harness<GridApp>, grid: Handle<PropertyGrid<Msg>>) -> i32 {
    let rect = h.widget_rect(grid).expect("laid out");
    rect.x + 2 + h.ui()[grid].name_width() + 2
}

fn click_row_name(h: &mut Harness<GridApp>, index: i32) {
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let width = h.ui()[grid].name_width();
    let y = row_y(h, rect, index);
    h.click(Point::new(rect.x + 2 + width / 2, y));
}

fn click_row_value(h: &mut Harness<GridApp>, index: i32) {
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let x = value_x(h, grid) + 5;
    let y = row_y(h, rect, index);
    h.click(Point::new(x, y));
}

fn click_drop_button(h: &mut Harness<GridApp>, index: i32) {
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let y = row_y(h, rect, index);
    h.click(Point::new(rect.right() - 2 - 8, y));
}

/// Clicks item `item` in an open drop-down anchored under row `index`.
fn click_drop_item(h: &mut Harness<GridApp>, index: i32, item: i32) {
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let row = row_height(h);
    let x = value_x(h, grid) + 20;
    let y = rect.y + 2 + index * row + row + 1 + item * row + row / 2;
    h.click(Point::new(x, y));
}

#[test]
fn renders_classic_in_both_schemes() {
    let mut h = harness();
    h.assert_snapshot("property_grid_classic");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("property_grid_windows_classic");
}

#[test]
fn renders_the_selected_rows_inline_editor() {
    let mut h = harness();
    let grid = h.app().grid;
    h.ui()[grid].set_selected(COLOR);
    h.assert_snapshot("property_grid_selected_color");
}

#[test]
fn renders_at_two_times() {
    let mut h = Harness::<GridApp>::scaled(400, 360, 2).expect("a GPU adapter");
    h.assert_snapshot("property_grid_2x");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn renders_the_selected_rows_editor_in_xp_and_vista() {
    let mut h = harness();
    let grid = h.app().grid;
    h.ui()[grid].set_selected(COLOR);
    h.ui()
        .set_theme(Theme::try_xp().expect("the XP theme is embedded"));
    h.assert_snapshot("property_grid_selected_color_xp");
    h.ui()
        .set_theme(Theme::try_vista().expect("the Vista theme is embedded"));
    h.assert_snapshot("property_grid_selected_color_vista");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn renders_in_xp_and_vista() {
    let mut h = harness();
    h.ui()
        .set_theme(Theme::try_xp().expect("the XP theme is embedded"));
    h.assert_snapshot("property_grid_xp");
    h.ui()
        .set_theme(Theme::try_vista().expect("the Vista theme is embedded"));
    h.assert_snapshot("property_grid_vista");
}

#[test]
fn arrows_home_end_and_pages_move_the_selection() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    let selected = |h: &mut Harness<GridApp>| h.ui()[grid].selected();
    assert_eq!(selected(&mut h), Some(NAME));

    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(CAPTION));
    assert_eq!(
        h.ui()[grid].top_row(),
        0,
        "moving to a row that is already visible does not scroll"
    );
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(COMPONENT));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(FONT_STYLE));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(NAME));
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(COMPONENT), "a page reaches the end");
    h.press_key(Key::PageUp, Modifiers::NONE);
    assert_eq!(selected(&mut h), Some(NAME), "page keys stay in range");

    // Only real changes are reported.
    let selects = h
        .app()
        .log
        .iter()
        .filter(|message| matches!(message, Msg::Select(_)))
        .count();
    assert_eq!(selects, 6);
}

#[test]
fn clicking_the_name_and_value_cells_selects_rows() {
    let mut h = harness();
    let grid = h.app().grid;
    h.render();
    click_row_name(&mut h, 2);
    assert_eq!(h.ui()[grid].selected(), Some(LEFT));
    click_row_name(&mut h, 3);
    assert_eq!(h.ui()[grid].selected(), Some(TOP));
    // A click on the value of a text row starts its inline edit without a change yet.
    click_row_value(&mut h, 1);
    assert_eq!(h.ui()[grid].selected(), Some(CAPTION));
    h.type_text("X");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].value(CAPTION),
        Some(&Value::Text("X".to_owned()))
    );
}

#[test]
fn the_selected_row_keeps_a_white_editor_without_focus() {
    let mut h = harness();
    let grid = h.app().grid;
    let after = h.app().after;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(CAPTION);
    // Focus elsewhere: the selection stays, the editor stays visible, but no caret is drawn.
    h.focus_widget(after);
    let image = h.render();
    let rect = h.widget_rect(grid).unwrap();
    let x = value_x(&mut h, grid) + 80;
    let selected_y = row_y(&mut h, rect, 1);
    let other_y = row_y(&mut h, rect, 0);
    assert_eq!(h.ui()[grid].selected(), Some(CAPTION));
    assert_eq!(
        image.pixel(x as u32, selected_y as u32),
        [0xff, 0xff, 0xff, 0xff],
        "the selected row's value cell is a white editor"
    );
    assert_eq!(
        image.pixel(x as u32, other_y as u32),
        [0xd4, 0xd0, 0xc8, 0xff],
        "an unselected row's value cell is the button-face background"
    );
}

#[test]
fn typing_commits_and_escape_reverts() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.press_key(Key::Down, Modifiers::NONE); // Caption
    // Enter enters the editor with the text selected; typing replaces it.
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("Hi");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].value(CAPTION),
        Some(&Value::Text("Hi".to_owned()))
    );
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Change(CAPTION, Value::Text("Hi".to_owned())))
    );

    // Escape puts the old value back and reports nothing.
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("Z");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].value(CAPTION),
        Some(&Value::Text("Hi".to_owned()))
    );
    let changes = h
        .app()
        .log
        .iter()
        .filter(|message| matches!(message, Msg::Change(..)))
        .count();
    assert_eq!(changes, 1);
}

#[test]
fn integer_rows_reject_letters_and_clamp_on_commit() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(LEFT);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("99999");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].value(LEFT),
        Some(&Value::Integer(1000)),
        "clamped to the row's maximum"
    );

    // A letter in the middle of an integer edit is rejected as if never typed.
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("1");
    h.type_text("a");
    h.type_text("2");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].value(LEFT), Some(&Value::Integer(12)));

    // Typing a letter on a closed integer row does not start an editor.
    h.type_text("x");
    assert!(!h.ui()[grid].has_drop_down());
    h.type_text("7");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].value(LEFT), Some(&Value::Integer(7)));
}

#[test]
fn boolean_rows_show_their_list_only_when_selected() {
    let mut h = harness();
    let grid = h.app().grid;
    h.render();
    // Clicking the right end of an unselected value cell selects the row but does not open
    // the list: the button only exists on the selected row's editor.
    click_drop_button(&mut h, 4);
    assert_eq!(h.ui()[grid].selected(), Some(ENABLED));
    assert!(!h.ui()[grid].has_drop_down());
    h.render();
    click_drop_button(&mut h, 4);
    assert!(h.ui()[grid].has_drop_down());
    click_drop_item(&mut h, 4, 1); // False
    assert!(!h.ui()[grid].has_drop_down());
    assert_eq!(h.ui()[grid].value(ENABLED), Some(&Value::Bool(false)));
    assert_eq!(h.ui()[grid].value(VISIBLE), Some(&Value::Bool(false)));
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Change(ENABLED, Value::Bool(false)))
    );

    // A double-click on the value toggles it back without opening the list.
    let rect = h.widget_rect(grid).unwrap();
    let x = value_x(&mut h, grid) + 5;
    let y = row_y(&mut h, rect, 4);
    h.double_click(Point::new(x, y));
    assert_eq!(h.ui()[grid].value(ENABLED), Some(&Value::Bool(true)));
    assert!(!h.ui()[grid].has_drop_down());
}

#[test]
fn enum_rows_open_a_list_and_double_click_cycles() {
    let mut h = harness();
    let grid = h.app().grid;
    h.render();
    let rect = h.widget_rect(grid).unwrap();
    let x = value_x(&mut h, grid) + 5;
    let y = row_y(&mut h, rect, 6);
    h.double_click(Point::new(x, y));
    assert_eq!(h.ui()[grid].value(ALIGN), Some(&Value::Enum(1)));
    h.double_click(Point::new(x, y));
    assert_eq!(h.ui()[grid].value(ALIGN), Some(&Value::Enum(2)));

    // Alt+Down opens the list; arrows move inside it and Enter picks.
    h.focus_widget(grid);
    h.ui()[grid].set_selected(ALIGN);
    h.press_key(Key::Down, Modifiers::ALT);
    assert!(h.ui()[grid].has_drop_down());
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[grid].has_drop_down());
    assert_eq!(h.ui()[grid].value(ALIGN), Some(&Value::Enum(4)));
}

#[test]
fn color_rows_pick_from_named_colors() {
    let mut h = harness();
    let grid = h.app().grid;
    h.render();
    click_row_name(&mut h, 7);
    h.render();
    click_drop_button(&mut h, 7);
    assert!(h.ui()[grid].has_drop_down());
    // The list opens scrolled to show the current color (Red, tenth of sixteen), so the
    // fifth visible row is Blue.
    click_drop_item(&mut h, 7, 4); // Blue
    assert_eq!(
        h.ui()[grid].value(COLOR),
        Some(&Value::Color(Color::rgb(0x0000ff)))
    );
    assert_eq!(
        h.ui()[grid].row_by_id(COLOR).unwrap().display_text(),
        "Blue"
    );
}

#[test]
fn nested_rows_expand_and_collapse() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(FONT_ROW);
    assert_eq!(h.ui()[grid].visible_rows(), 13);
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(true));

    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(false));
    assert_eq!(h.ui()[grid].visible_rows(), 10);
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(true));
    // Right again steps into the first child.
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[grid].selected(), Some(FONT_NAME));
    // Left on a child goes back to its parent.
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.ui()[grid].selected(), Some(FONT_ROW));

    // The plus and minus keys work too.
    h.press_key(Key::Char('-'), Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(false));
    h.press_key(Key::Char('+'), Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(true));
}

#[test]
fn ellipsis_rows_activate_from_the_keyboard_button_and_double_click() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    h.ui()[grid].set_selected(FONT_ROW);
    h.press_key(Key::Enter, command_modifiers());
    assert_eq!(h.app().log.last(), Some(&Msg::Activate(FONT_ROW)));

    let rect = h.widget_rect(grid).unwrap();
    let value = value_x(&mut h, grid);
    let y = row_y(&mut h, rect, 8);
    let button = Point::new(rect.right() - 2 - 10, y);
    h.click(button);
    assert_eq!(h.app().log.last(), Some(&Msg::Activate(FONT_ROW)));

    h.double_click(Point::new(value + 5, y));
    assert_eq!(h.app().log.last(), Some(&Msg::Activate(FONT_ROW)));
}

#[test]
fn the_divider_drags_to_resize_the_name_column() {
    let mut h = harness();
    let grid = h.app().grid;
    h.render();
    let rect = h.widget_rect(grid).unwrap();
    let before = h.ui()[grid].name_width();
    let divider = rect.x + 2 + before;
    let y = row_y(&mut h, rect, 3);
    h.drag(Point::new(divider, y), Point::new(divider + 34, y));
    let after = h.ui()[grid].name_width();
    assert_eq!(after, before + 34);
    // The value cells moved with it: clicking one still selects the row.
    click_row_value(&mut h, 1);
    assert_eq!(h.ui()[grid].selected(), Some(CAPTION));
}

#[test]
fn the_wheel_and_scroll_bar_scroll_the_rows() {
    let mut h = harness();
    let grid = h.app().grid;
    // A short grid shows five rows, so there is a scroll bar.
    h.ui()[grid].set_bounds(10, 10, 320, 90);
    h.render();
    let rect = h.widget_rect(grid).unwrap();
    assert_eq!(h.ui()[grid].top_row(), 0);
    h.wheel(Point::new(rect.x + 40, rect.y + 20), -1);
    assert_eq!(h.ui()[grid].top_row(), 3);
    // The down arrow scrolls one more row.
    h.click(Point::new(rect.right() - 2 - 8, rect.bottom() - 2 - 8));
    assert_eq!(h.ui()[grid].top_row(), 4);
    // A click on a row selects the row that is there after scrolling.
    click_row_name(&mut h, 0);
    assert!(h.ui()[grid].selected().is_some());
}

#[test]
fn programmatic_setters_are_silent() {
    let mut h = harness();
    let grid = h.app().grid;
    h.focus_widget(grid);
    let before = h.app().log.len();
    h.ui()[grid].set_value(CAPTION, Value::Text("Changed".to_owned()));
    h.ui()[grid].set_selected(FONT_ROW);
    h.ui()[grid].set_rows(sample_rows());
    h.ui()[grid].expand(FONT_ROW, false);
    h.ui()[grid].set_name_width(100);
    h.render();
    assert_eq!(h.app().log.len(), before, "no user action, no message");
    assert_eq!(
        h.ui()[grid].value(CAPTION),
        Some(&Value::Text("&OK".to_owned())),
        "set_rows replaced the programmatic value"
    );
    assert_eq!(h.ui()[grid].is_expanded(FONT_ROW), Some(false));
}

#[test]
fn accessibility_reports_role_name_value_and_state() {
    let h = harness();
    let grid = h.app().grid;
    let info = h.accessible(grid).expect("an accessible widget");
    assert_eq!(info.role, bevel::Role::PropertyGrid);
    assert_eq!(info.name, "Properties");
    assert_eq!(info.value.as_deref(), Some("Name = Button1"));
    assert_eq!(h.find::<PropertyGrid<Msg>>("Properties"), Some(grid));
    // A selected boolean row exposes its state.
    let mut h = h;
    h.ui()[grid].set_selected(ENABLED);
    let info = h.accessible(grid).unwrap();
    assert_eq!(info.checked, Some(CheckState::Checked));
    assert_eq!(info.value.as_deref(), Some("Enabled = True"));
}

#[test]
fn tab_leaves_the_grid_and_arrows_move_the_rows() {
    let mut h = harness();
    let grid = h.app().grid;
    let after = h.app().after;
    h.focus_widget(grid);
    let first = h.ui()[grid].selected();
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(
        h.ui()[grid].selected(),
        Some(CAPTION),
        "Down moves to the next row"
    );
    assert_ne!(h.ui()[grid].selected(), first);
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[grid].selected(), first, "Up moves back");
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(after), "Tab leaves the property grid forward");
    h.focus_widget(grid);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(
        h.has_focus(after),
        "Shift+Tab leaves the property grid backward"
    );
}

// --- Categorized rows and the description pane (VS2002's Properties window) ---

const CAT_APPEARANCE: PropertyId = PropertyId::new(200);
const CAT_BACK_COLOR: PropertyId = PropertyId::new(201);
const CAT_TEXT: PropertyId = PropertyId::new(202);
const CAT_LAYOUT: PropertyId = PropertyId::new(203);
const CAT_LOCATION: PropertyId = PropertyId::new(204);
const CAT_LOCATION_X: PropertyId = PropertyId::new(205);
const CAT_BEHAVIOR: PropertyId = PropertyId::new(206);
const CAT_ENABLED: PropertyId = PropertyId::new(207);

struct CategoryApp {
    grid: Handle<PropertyGrid<Msg>>,
}

fn category_rows() -> Vec<PropertyRow> {
    vec![
        PropertyRow::category(
            "Appearance",
            vec![
                PropertyRow::color("BackColor", Color::rgb(0xf0f0f0))
                    .id(CAT_BACK_COLOR)
                    .with_description("The background color of the control."),
                PropertyRow::text("Text", "Form1")
                    .id(CAT_TEXT)
                    .with_description("The text associated with the control."),
            ],
        )
        .id(CAT_APPEARANCE),
        PropertyRow::category(
            "Layout",
            vec![
                PropertyRow::ellipsis("Location", "0, 0")
                    .id(CAT_LOCATION)
                    .with_description("The upper-left corner of the control, in pixels.")
                    .child(
                        PropertyRow::integer("X", 0, 0, 4000)
                            .id(CAT_LOCATION_X)
                            .with_description("The horizontal position."),
                    ),
            ],
        )
        .id(CAT_LAYOUT),
        PropertyRow::category(
            "Behavior",
            vec![
                PropertyRow::bool("Enabled", true)
                    .id(CAT_ENABLED)
                    .with_description("Determines whether the control responds to input."),
            ],
        )
        .id(CAT_BEHAVIOR),
    ]
}

impl Application for CategoryApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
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
            .caption("Categorized properties")
            .position(8, 8)
            .size(360, 340);
        let mut widget = PropertyGrid::new()
            .name("Properties")
            .description(true)
            .bounds(10, 10, 320, 300);
        for row in category_rows() {
            widget = widget.row(row);
        }
        let grid = form.add(widget.on_change(Msg::Change).on_select(Msg::Select));
        CategoryApp { grid }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        let _ = message;
    }
}

fn category_harness() -> Harness<CategoryApp> {
    Harness::new(400, 380).expect("a GPU adapter")
}

#[test]
fn renders_the_categories_and_the_description_pane() {
    let mut h = category_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_selected(CAT_TEXT);
    h.assert_snapshot("property_grid_categories");
    #[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
    {
        h.ui()
            .set_theme(Theme::try_xp().expect("the XP theme is embedded"));
        h.assert_snapshot("property_grid_categories_xp");
        h.ui()
            .set_theme(Theme::try_vista().expect("the Vista theme is embedded"));
        h.assert_snapshot("property_grid_categories_vista");
    }
}

#[test]
fn the_description_pane_follows_the_selection() {
    let mut h = category_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_selected(CAT_BACK_COLOR);
    assert_eq!(
        h.ui()[grid].selected_description(),
        Some("The background color of the control.")
    );
    h.ui()[grid].set_selected(CAT_TEXT);
    assert_eq!(
        h.ui()[grid].selected_description(),
        Some("The text associated with the control.")
    );
    h.ui()[grid].set_selected(CAT_ENABLED);
    assert_eq!(
        h.ui()[grid].selected_description(),
        Some("Determines whether the control responds to input.")
    );
}

#[test]
fn category_rows_span_the_grid_and_expand() {
    let mut h = category_harness();
    let grid = h.app().grid;
    assert!(matches!(
        h.ui()[grid].rows()[0].kind(),
        PropertyKind::Category
    ));
    assert_eq!(h.ui()[grid].is_expanded(CAT_APPEARANCE), Some(true));
    h.ui()[grid].set_selected(CAT_APPEARANCE);
    h.focus_widget(grid);
    // Enter on a category toggles its children, as the 2002 inspector does.
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(CAT_APPEARANCE), Some(false));
    assert!(h.ui()[grid].row_by_id(CAT_TEXT).is_some());
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[grid].is_expanded(CAT_APPEARANCE), Some(true));
    // The nested Location row keeps its own expander inside the category.
    assert_eq!(h.ui()[grid].is_expanded(CAT_LOCATION), Some(false));
    h.ui()[grid].expand(CAT_LOCATION, true);
    assert_eq!(h.ui()[grid].is_expanded(CAT_LOCATION), Some(true));
}

#[test]
fn the_description_pane_can_be_hidden() {
    let mut h = category_harness();
    let grid = h.app().grid;
    assert!(h.ui()[grid].has_visible_description());
    h.ui()[grid].set_description_visible(false);
    assert!(!h.ui()[grid].has_visible_description());
    h.ui()[grid].set_description_visible(true);
    assert!(h.ui()[grid].has_visible_description());
}

// ---------------------------------------------------------------------------
// Picture, named color, multiline, changed/Reset and multi-selection rows

const PICTURE: PropertyId = PropertyId::new(20);
const CUSTOM_COLOR: PropertyId = PropertyId::new(21);
const NOTES: PropertyId = PropertyId::new(22);
const CHANGED: PropertyId = PropertyId::new(23);
const DIFFERENT: PropertyId = PropertyId::new(24);
const ORDINARY: PropertyId = PropertyId::new(25);

#[derive(Debug, Clone, PartialEq)]
enum ExtraMsg {
    Change(PropertyId, Value),
    Activate(PropertyId),
    Reset(PropertyId),
}

struct ExtraApp {
    grid: Handle<PropertyGrid<ExtraMsg>>,
    log: Vec<ExtraMsg>,
}

fn extra_rows() -> Vec<PropertyRow> {
    let red = bevel::Image::from_rgba(4, 4, [255u8, 0, 0, 255].repeat(16)).unwrap();
    vec![
        PropertyRow::picture("Picture", red).id(PICTURE),
        PropertyRow::color("Color", Color::rgb(0x336699))
            .id(CUSTOM_COLOR)
            .color_name("Dialog")
            .palette([
                ("Dialog", Color::rgb(0x336699)),
                ("Text", Color::rgb(0x101010)),
                ("Highlight", Color::rgb(0x000080)),
            ]),
        PropertyRow::multiline("Notes", "Line one\nLine two\nLine three").id(NOTES),
        PropertyRow::integer("Changed", 9, 0, 100)
            .id(CHANGED)
            .default_value(Value::Integer(5)),
        PropertyRow::text("Name", "Same")
            .id(DIFFERENT)
            .different(true),
        PropertyRow::text("Ordinary", "Value").id(ORDINARY),
    ]
}

impl Application for ExtraApp {
    type Message = ExtraMsg;
    fn init(ui: &mut Ui<ExtraMsg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut widget = PropertyGrid::new().bounds(4, 4, 340, 300);
        for row in extra_rows() {
            widget = widget.row(row);
        }
        let grid = ui.form().size(360, 320).add(
            widget
                .on_change(ExtraMsg::Change)
                .on_activate(ExtraMsg::Activate)
                .on_reset(ExtraMsg::Reset),
        );
        ExtraApp {
            grid,
            log: Vec::new(),
        }
    }
    fn update(&mut self, message: ExtraMsg, _ui: &mut Ui<ExtraMsg>) {
        self.log.push(message);
    }
}

fn extra_harness() -> Harness<ExtraApp> {
    Harness::new(420, 380).expect("a GPU adapter")
}

#[test]
fn picture_rows_draw_a_fitted_preview_and_activate_the_button() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let image = h.render();
    assert!(
        h.ui()[grid]
            .row_by_id(PICTURE)
            .unwrap()
            .value()
            .as_picture()
            .is_some()
    );
    // The red 4×4 picture is drawn fitted in the picture row's value area.
    let mut found = false;
    for y in (rect.y + 2)..(rect.y + 52).min(image.height as i32) {
        for x in (rect.x + 120)..(rect.x + 320).min(image.width as i32) {
            let i = ((y * image.width as i32 + x) * 4) as usize;
            if (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]) == (255, 0, 0) {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    assert!(found, "the picture preview is drawn fitted");
    // Clicking the `…` button at the right activates the row.
    h.click(Point::new(rect.right() - 12, rect.y + 24));
    assert_eq!(h.app().log.last(), Some(&ExtraMsg::Activate(PICTURE)));
}

#[test]
fn named_color_rows_show_their_name_and_offer_other() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    assert_eq!(
        h.ui()[grid].row_by_id(CUSTOM_COLOR).unwrap().display_text(),
        "Dialog"
    );
    let rect = h.widget_rect(grid).unwrap();
    // Select the color row (it is the second row, after the 48 px picture row).
    let base = h.ui().text_size("Ag", false).height + 3;
    let y = rect.y + 2 + 48 + base / 2;
    h.click(Point::new(rect.x + 20, y));
    assert_eq!(h.ui()[grid].selected(), Some(CUSTOM_COLOR));
    // Open its list and pick the final "Other..." entry.
    let value_x = rect.x + 2 + h.ui()[grid].name_width() + 2 + 6;
    h.click(Point::new(value_x, y));
    h.focus_widget(grid);
    h.press_key(Key::Down, Modifiers::ALT);
    assert!(h.ui()[grid].has_drop_down());
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[grid].has_drop_down());
    assert_eq!(h.app().log.last(), Some(&ExtraMsg::Activate(CUSTOM_COLOR)));
    assert_eq!(
        h.ui()[grid].value(CUSTOM_COLOR),
        Some(&Value::Color(Color::rgb(0x336699))),
        "Other... does not overwrite the color"
    );
}

#[test]
fn a_selected_named_color_row_does_not_clip_its_text() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let base = h.ui().text_size("Ag", false).height + 3;
    let y = rect.y + 2 + 48 + base / 2;
    // Select the color row so it paints with the sunken value editor.
    h.click(Point::new(rect.x + 20, y));
    assert_eq!(h.ui()[grid].selected(), Some(CUSTOM_COLOR));
    let text_span = |h: &mut Harness<ExtraApp>, row_y: i32, color: bevel::Color| {
        let image = h.render();
        let x0 = (rect.x + 2 + h.ui()[grid].name_width() + 2 + 24) as u32;
        let x1 = (rect.x + 2 + h.ui()[grid].name_width() + 2 + 80) as u32;
        let mut top = None;
        let mut bottom = None;
        for py in (row_y as u32)..((row_y + base) as u32) {
            for px in x0..x1 {
                let i = ((py * image.width + px) * 4) as usize;
                let pixel = (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]);
                if pixel == (color.r, color.g, color.b) {
                    top = Some(top.map_or(py, |v: u32| v.min(py)));
                    bottom = Some(bottom.map_or(py, |v: u32| v.max(py)));
                }
            }
        }
        (top, bottom)
    };
    let selected_color = h.ui().scheme().window_text;
    let selected = text_span(&mut h, y - base / 2, selected_color);
    // Select another row; the color row paints unselected (plain text).
    h.ui()[grid].set_selected(ORDINARY);
    assert_eq!(h.ui()[grid].selected(), Some(ORDINARY));
    let unselected_color = h.ui().scheme().value_text;
    let unselected = text_span(&mut h, y - base / 2, unselected_color);
    assert_eq!(
        selected, unselected,
        "the selected value editor shows the same full glyph height as an unselected row"
    );
}

#[test]
fn multiline_rows_are_taller_and_edit_in_their_own_memo() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    let rect = h.widget_rect(grid).unwrap();
    let base = h.ui().text_size("Ag", false).height + 3;
    let notes_y = rect.y + 2 + 48 + base; // Notes starts below the 48 px picture row.
    let multiline_height = (base - 3) * 3 + 3;
    let third_line_y = notes_y + base * 2 + base / 2;
    // Clicking the ordinary row (which lies below the three-line Notes row) selects it,
    // proving the taller row pushes the following rows down.
    let ordinary_y = notes_y + multiline_height + base + base + base / 2;
    h.click(Point::new(rect.x + 20, ordinary_y));
    assert_eq!(h.ui()[grid].selected(), Some(ORDINARY));
    assert!(third_line_y < ordinary_y);

    // Edit Notes: Enter starts the inline multiline memo, typing and Enter add lines,
    // Ctrl+Enter commits.
    h.ui()[grid].set_selected(NOTES);
    h.focus_widget(grid);
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("X");
    h.press_key(Key::Enter, Modifiers::NONE);
    h.type_text("Y");
    h.press_key(Key::Enter, command_modifiers());
    let text = h.ui()[grid]
        .value(NOTES)
        .and_then(Value::as_text)
        .unwrap_or("")
        .to_owned();
    assert!(text.contains('X') && text.contains('Y'), "{text:?}");
    assert!(
        text.lines().count() >= 2,
        "the memo accepts line breaks: {text:?}"
    );
    assert!(
        matches!(
            h.app().log.last(),
            Some(ExtraMsg::Change(NOTES, Value::Text(_)))
        ),
        "{:?}",
        h.app().log.last()
    );
}

#[test]
fn changed_rows_offer_reset_in_their_context_menu() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    let base = h.ui().text_size("Ag", false).height + 3;
    let rect = h.widget_rect(grid).unwrap();
    let changed_y = rect.y + 2 + 48 + base + ((base - 3) * 3 + 3) + base / 2;
    assert!(h.ui()[grid].row_by_id(CHANGED).unwrap().is_changed());
    h.right_click(Point::new(rect.x + 30, changed_y));
    assert!(h.ui().has_popup(), "the changed row opens a menu");
    let items: Vec<String> = h.menu_items().into_iter().map(|(name, _)| name).collect();
    assert_eq!(items, ["Reset"]);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log.last(), Some(&ExtraMsg::Reset(CHANGED)));

    // An unchanged row has no Reset menu.
    let ordinary_y = rect.y + 2 + 48 + base + ((base - 3) * 3 + 3) + base + base + base / 2;
    h.right_click(Point::new(rect.x + 30, ordinary_y));
    assert!(!h.ui().has_popup());
}

#[test]
fn different_rows_show_different_and_setters_are_silent() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    assert_eq!(
        h.ui()[grid].row_by_id(DIFFERENT).unwrap().display_text(),
        "(different)"
    );
    assert!(h.ui()[grid].row_by_id(DIFFERENT).unwrap().is_different());
    h.ui()[grid].set_different(DIFFERENT, false);
    assert_eq!(
        h.ui()[grid].row_by_id(DIFFERENT).unwrap().display_text(),
        "Same"
    );
    h.ui()[grid].set_changed(CHANGED, false);
    h.ui()[grid].set_changed(ORDINARY, true);
    assert!(!h.ui()[grid].row_by_id(CHANGED).unwrap().is_changed());
    assert!(h.ui()[grid].row_by_id(ORDINARY).unwrap().is_changed());
    assert!(h.app().log.is_empty(), "programmatic setters send nothing");
}

#[test]
fn different_multiline_rows_paint_the_different_value() {
    let mut h = extra_harness();
    let grid = h.app().grid;
    h.ui()[grid].set_selected(PICTURE);
    let before = h.render();
    h.ui()[grid].set_different(NOTES, true);
    let after = h.render();
    let rect = h.widget_rect(grid).unwrap();
    let base = h.ui().text_size("Ag", false).height + 3;
    let notes_y = rect.y + 2 + 48 + base;
    let mut changed = 0;
    for y in (notes_y as u32)..((notes_y + (base - 3) * 3 + 3) as u32) {
        for x in (rect.x as u32)..((rect.x + 340) as u32) {
            if before.pixel(x, y) != after.pixel(x, y) {
                changed += 1;
            }
        }
    }
    assert!(
        changed > 0,
        "the multiline value is redrawn as '(different)'"
    );
    assert_eq!(
        h.ui()[grid].row_by_id(NOTES).unwrap().display_text(),
        "(different)"
    );
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn selected_text_row_editor_keeps_the_full_glyph_height_in_luna_dark() {
    let mut h = harness();
    let theme = Theme::try_xp().expect("the XP theme is embedded");
    let dark = theme.scheme("Luna Dark").expect("Luna Dark").clone();
    h.ui().set_theme(theme);
    h.ui().set_scheme(dark);
    let grid = h.app().grid;
    h.ui()[grid].set_selected(CAPTION);
    let rect = h.widget_rect(grid).unwrap();
    let row_h = h.ui().text_size("Ag", false).height + 3;
    let caption_y = rect.y + 2 + row_h;
    let value_x = rect.x + 2 + h.ui()[grid].name_width() + 2;
    let span = |h: &mut Harness<GridApp>| {
        let image = h.render();
        let background = image.pixel((value_x + 110) as u32, (caption_y + row_h / 2) as u32);
        let mut top = None;
        let mut bottom = None;
        for py in ((caption_y + 2) as u32)..((caption_y + row_h - 2) as u32) {
            for px in ((value_x + 4) as u32)..((value_x + 80) as u32) {
                if image.pixel(px, py) != background {
                    top = Some(top.map_or(py, |v: u32| v.min(py)));
                    bottom = Some(bottom.map_or(py, |v: u32| v.max(py)));
                }
            }
        }
        (top, bottom)
    };
    let selected = span(&mut h);
    h.ui()[grid].set_selected(LEFT);
    let unselected = span(&mut h);
    assert!(selected.0.is_some() && unselected.0.is_some());
    assert_eq!(
        selected, unselected,
        "the selected editor shows the same full glyph rows as an unselected row"
    );
}
