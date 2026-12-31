//! Part coverage: every theme part the widgets request must exist in XP and Vista (see
//! docs/testing.md).
//! 16).
//!
//! `theme_features.rs` proves that every part XP defines has a Vista counterpart. This test
//! closes the other end: it renders the whole widget set, in every state it can reach, and
//! records the full `Class.Part.State` names the widgets actually ask for. A name that neither
//! XP nor Vista defines would silently fall back to Classic drawing, which is exactly the bug
//! rule that "a test fails if a widget asks for a part the active theme lacks" asks for.
//!
//! The recorder is `bevel::testing::record_requests`; it is inert outside the capture.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::{
    Align, Anchors, Application, Button, CheckBox, Column, ComboBox,
    ComboStyle::*,
    Font, GroupBox, Handle, Header, Key, ListBox, ListItem, ListView, Menu, MenuItem, Modifiers,
    PageControl, Panel, Point, ProgressBar, PropertyGrid, PropertyId, PropertyRow, RadioButton,
    Rect, ScrollBar, ScrollBox, SpinEdit, Splitter, StatusBar, StatusPanel, TabSheet, Theme,
    TickMarks, ToolBar, ToolButton, TrackBar, TreeNode, TreeView, Ui, Widget,
    testing::{Harness, record_requests},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn register_fonts(ui: &mut Ui<()>) {
    ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
    ui.set_theme_font(
        "bevel XP Sans",
        Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
    );
    ui.set_theme_font(
        "bevel UI Sans",
        Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
    );
}

/// The widget sheet: one resizable form with every themed control and the states a pointer,
/// the keyboard or a setter can reach.
struct Widgets {
    hot_button: Handle<Button<()>>,
    pressed_button: Handle<Button<()>>,
    focused_button: Handle<Button<()>>,
    check_plain: Handle<CheckBox<()>>,
    check_hot: Handle<CheckBox<()>>,
    check_pressed: Handle<CheckBox<()>>,
    radio_hot: Handle<RadioButton<()>>,
    radio_pressed: Handle<RadioButton<()>>,
    edit: Handle<bevel::Edit<()>>,
    list: Handle<ListBox<()>>,
    combo: Handle<ComboBox<()>>,
    tree: Handle<TreeView<()>>,
    list_view: Handle<ListView<()>>,
    header: Handle<Header<()>>,
    pages: Handle<PageControl<()>>,
    tabs: Handle<bevel::TabControl<()>>,
    vertical_scroll: Handle<ScrollBar<()>>,
    horizontal_scroll: Handle<ScrollBar<()>>,
    trackbars: [Handle<TrackBar<()>>; 6],
    spin: Handle<SpinEdit<()>>,
    #[allow(dead_code)]
    calendar: Handle<bevel::MonthCalendar<()>>,
    #[allow(dead_code)]
    picker: Handle<bevel::DateTimePicker<()>>,
    #[allow(dead_code)]
    time_picker: Handle<bevel::DateTimePicker<()>>,
    toolbar: Handle<ToolBar<()>>,
    grid: Handle<PropertyGrid<()>>,
    form: bevel::FormId,
}

impl Application for Widgets {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        ui.set_keyboard_cues(bevel::KeyboardCues::Always);
        let mut form = ui
            .form()
            .caption("Part coverage")
            .position(8, 8)
            .size(780, 560)
            .menu(
                Menu::new()
                    .submenu(
                        "&File",
                        Menu::new()
                            .item(MenuItem::new("&New").with_shortcut(bevel::Shortcut::ctrl('n')))
                            .item(MenuItem::new("&Open...").enabled(false))
                            .separator()
                            .submenu("&Recent", Menu::new().item(MenuItem::new("&A file"))),
                    )
                    .submenu(
                        "&View",
                        Menu::new()
                            .item(MenuItem::new("&Toolbar").checked(true))
                            .item(MenuItem::new("&Status Bar"))
                            .separator()
                            .item(MenuItem::new("&Large Icons").radio(true).checked(true))
                            .item(MenuItem::new("S&mall Icons").radio(true))
                            .separator()
                            .submenu("&Theme", Menu::new().item(MenuItem::new("&XP"))),
                    )
                    .submenu("&Help", Menu::new().item(MenuItem::new("&About"))),
            );
        let toolbar = form.add(
            ToolBar::new()
                .show_captions(true)
                .list(true)
                .auto_size(false)
                .button(ToolButton::new("New"))
                .button(ToolButton::new("Open"))
                .button(ToolButton::separator())
                .button(ToolButton::check("Bold").down(true))
                .button(ToolButton::check("Italic"))
                .button(ToolButton::new("Disabled").enabled(false))
                .button(ToolButton::drop_down("Views", Menu::new()))
                .align(Align::None)
                .bounds(0, 0, 770, 29),
        );
        form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").width(100))
                .panel(StatusPanel::new("Lowered").bevel(bevel::PanelBevel::Lowered))
                .panel(StatusPanel::new("Line 1, Col 1"))
                .align(Align::Bottom)
                .bounds(0, 0, 0, 20),
        );

        // Core controls, with one instance per state.
        let hot_button = form.add(Button::new("Hot").bounds(8, 36, 70, 23));
        let pressed_button = form.add(Button::new("Pressed").bounds(84, 36, 70, 23));
        form.add(Button::new("Normal").bounds(160, 36, 70, 23));
        form.add(Button::new("Default").bounds(236, 36, 70, 23).default(true));
        form.add(
            Button::new("Disabled")
                .bounds(312, 36, 70, 23)
                .enabled(false),
        );
        let focused_button = form.add(Button::new("Focused").bounds(388, 36, 70, 23));
        let check_plain = form.add(CheckBox::new("Check").bounds(8, 64, 70, 17));
        let check_hot = form.add(
            CheckBox::new("Hot check")
                .bounds(84, 64, 90, 17)
                .checked(true),
        );
        let check_pressed = form.add(CheckBox::new("Pressed check").bounds(180, 64, 110, 17));
        form.add(
            CheckBox::new("Disabled check")
                .bounds(296, 64, 110, 17)
                .checked(true)
                .enabled(false),
        );
        form.add(
            CheckBox::new("Disabled unchecked")
                .bounds(540, 36, 130, 17)
                .enabled(false),
        );
        let radio_hot = form.add(RadioButton::new("Hot radio").bounds(8, 86, 90, 17));
        let radio_pressed = form.add(RadioButton::new("Pressed radio").bounds(104, 86, 110, 17));
        form.add(RadioButton::new("Radio three").bounds(220, 86, 110, 17));
        form.add(GroupBox::new("Group").bounds(408, 64, 120, 42));
        form.add(bevel::Label::new("Label").bounds(540, 64, 100, 17));
        form.add(
            bevel::Edit::new("Enabled")
                .bounds(8, 110, 130, 23)
                .on_change(|_| ()),
        );
        form.add(
            bevel::Edit::new("Read only")
                .bounds(144, 110, 130, 23)
                .read_only(true),
        );
        form.add(
            bevel::Edit::new("Disabled")
                .bounds(280, 110, 130, 23)
                .enabled(false),
        );
        let edit = form.add(bevel::Edit::new("Selected text").bounds(416, 110, 130, 23));
        form.add(
            bevel::Memo::new("Memo\ntext")
                .word_wrap(false)
                .with_scroll_bars(bevel::ScrollBars::Both)
                .bounds(540, 88, 224, 48),
        );

        // Lists, combo boxes, a tree, a header and a list view.
        let list = form.add(
            ListBox::new()
                .items((0..20).map(|i| format!("Item {i}")))
                .with_selected(1)
                .bounds(8, 142, 130, 100),
        );
        form.add(
            ListBox::new()
                .items((0..6).map(|i| format!("Off {i}")))
                .with_selected(2)
                .enabled(false)
                .bounds(144, 142, 130, 60),
        );
        let combo = form.add(
            ComboBox::new()
                .style(DropDownList)
                .items((0..10).map(|i| format!("Choice {i}")))
                .with_selected(1)
                .bounds(144, 208, 130, 22),
        );
        form.add(
            ComboBox::new()
                .style(DropDownList)
                .items(["Off", "Two"])
                .with_selected(0)
                .enabled(false)
                .bounds(144, 236, 130, 22),
        );
        form.add(
            ComboBox::new()
                .items(["Editable", "Second"])
                .bounds(144, 264, 130, 22),
        );
        let tree = form.add(
            TreeView::new()
                .hide_selection(false)
                .bounds(280, 142, 150, 100),
        );
        let header = form.add(
            Header::new()
                .column(Column::new("Name").with_width(90))
                .column(Column::new("Size").with_width(60))
                .sort_indicator(Some((0, true)))
                .align(Align::None)
                .auto_size(false)
                .bounds(438, 142, 150, 18),
        );
        let list_view = form.add(
            ListView::new()
                .column(Column::new("Name").with_width(100))
                .column(
                    Column::new("Size")
                        .with_width(50)
                        .with_alignment(bevel::Alignment::Right),
                )
                .items([
                    ListItem::new("readme.txt").subitem("4 KB"),
                    ListItem::new("letter.doc").subitem("22 KB"),
                ])
                .bounds(438, 162, 150, 80),
        );

        // Tabs: first, middle and last in every state.
        let pages = form.add(
            PageControl::new()
                .bounds(600, 142, 170, 130)
                .on_change(|_| ()),
        );
        let first = form.add_to(pages, TabSheet::new("&One"));
        form.add_to(first, Panel::new().bounds(8, 8, 60, 30));
        form.add_to(pages, TabSheet::new("&Two"));
        form.add_to(pages, TabSheet::new("T&hree"));
        let tabs = form.add(
            bevel::TabControl::new()
                .tabs(["&Alpha", "&Beta", "&Gamma"])
                .align(Align::None)
                .auto_size(false)
                .bounds(600, 280, 170, 60),
        );

        // Splitters, a scroll box, both scroll bars, progress and track bars.
        form.add(Splitter::new().align(Align::None).bounds(8, 250, 3, 80));
        let splitter_panel = form.add(Panel::new().bounds(280, 470, 180, 30));
        form.add_to(
            splitter_panel,
            Splitter::new().align(Align::Top).bounds(0, 0, 0, 3),
        );
        let scroll_box = form.add(ScrollBox::new().align(Align::None).bounds(12, 250, 120, 80));
        form.add_to(scroll_box, Panel::new().bounds(4, 4, 220, 160));
        let vertical_scroll = form.add(
            ScrollBar::vertical()
                .range(100, 40)
                .with_position(20)
                .bounds(280, 250, 17, 100),
        );
        let horizontal_scroll = form.add(
            ScrollBar::horizontal()
                .range(100, 20)
                .with_position(20)
                .bounds(300, 250, 120, 17),
        );
        form.add(
            ProgressBar::horizontal()
                .with_position(35)
                .bounds(438, 250, 120, 16),
        );
        form.add(
            ProgressBar::horizontal()
                .with_position(65)
                .smooth(true)
                .bounds(438, 270, 120, 16),
        );
        form.add(
            ProgressBar::vertical()
                .with_position(40)
                .bounds(566, 250, 16, 80),
        );

        // Six track bars, one per thumb shape, each with the same centered position so a
        // pointer at the control's center is on the thumb.
        let track = |form: &mut bevel::FormBuilder<()>, orientation: &str, ticks, x, y, w, h| {
            let bar = if orientation == "h" {
                TrackBar::horizontal()
            } else {
                TrackBar::vertical()
            };
            form.add(
                bar.with_range(0, 2)
                    .with_position(1)
                    .wide_channel(false)
                    .tick_marks(ticks)
                    .bounds(x, y, w, h),
            )
        };
        let trackbars = [
            track(&mut form, "h", TickMarks::BottomRight, 640, 350, 110, 29),
            track(&mut form, "h", TickMarks::TopLeft, 640, 384, 110, 29),
            track(&mut form, "h", TickMarks::None, 640, 418, 110, 29),
            track(&mut form, "v", TickMarks::BottomRight, 600, 350, 29, 100),
            track(&mut form, "v", TickMarks::TopLeft, 760, 350, 29, 100),
            track(&mut form, "v", TickMarks::None, 700, 350, 29, 100),
        ];

        form.add(
            bevel::Label::new("Anchored")
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .bounds(700, 480, 60, 17),
        );
        let spin = form.add(
            SpinEdit::new()
                .range(0, 10)
                .with_value(3)
                .bounds(560, 480, 121, 21),
        );
        let calendar = form.add(
            bevel::MonthCalendar::new()
                .with_date(bevel::Date::new(2026, 12, 12))
                .today(bevel::Date::new(2026, 12, 12))
                .bounds(8, 340, 160, 147),
        );
        let picker = form.add(
            bevel::DateTimePicker::new(bevel::DtpStyle::ShortDate)
                .with_date(Some(bevel::Date::new(2026, 12, 12)))
                .show_none(true)
                .bounds(180, 340, 92, 21),
        );
        let time_picker = form.add(
            bevel::DateTimePicker::new(bevel::DtpStyle::Time)
                .with_time(Some(bevel::Time::new(10, 4, 1)))
                .bounds(180, 370, 92, 21),
        );

        // A property grid: the field, the inline editor, the drop buttons, an ellipsis button,
        // an expander and a read-only row.
        let grid = form.add(
            PropertyGrid::new()
                .bounds(280, 350, 220, 110)
                .row(PropertyRow::text("Name", "Button1").id(0))
                .row(PropertyRow::text("Caption", "OK").id(1))
                .row(PropertyRow::bool("Enabled", true).id(2))
                .row(PropertyRow::choice("Align", ["alNone", "alTop"], 0).id(3))
                .row(PropertyRow::color("Color", bevel::Color::rgb(0xff0000)).id(4))
                .row(
                    PropertyRow::ellipsis("Font", "Tahoma")
                        .id(5)
                        .expanded(true)
                        .child(PropertyRow::text("Name", "Tahoma").id(6)),
                )
                .row(PropertyRow::read_only("Component", "TButton").id(7)),
        );

        Widgets {
            hot_button,
            pressed_button,
            focused_button,
            check_plain,
            check_hot,
            check_pressed,
            radio_hot,
            radio_pressed,
            edit,
            list,
            combo,
            tree,
            list_view,
            header,
            pages,
            tabs,
            vertical_scroll,
            horizontal_scroll,
            trackbars,
            spin,
            calendar,
            picker,
            time_picker,
            toolbar,
            grid,
            form: form.id(),
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn centre(rect: Rect) -> Point {
    Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn hover<A: Application, W: Widget<A::Message>>(h: &mut Harness<A>, widget: Handle<W>) {
    let rect = h.widget_rect(widget).expect("the widget is shown");
    h.pointer_move(centre(rect));
    h.render();
}

fn press<A: Application, W: Widget<A::Message>>(h: &mut Harness<A>, widget: Handle<W>) {
    let rect = h.widget_rect(widget).expect("the widget is shown");
    let point = centre(rect);
    h.pointer_move(point);
    h.pointer_down();
    h.render();
    // Let go away from the widget so a press does not become a click that closes something.
    h.pointer_move(Point::new(rect.right() + 20, rect.bottom() + 20));
    h.pointer_up();
    h.render();
}

/// Drives one track bar through Normal, Hot, Pressed and Disabled.
fn drive_trackbar(h: &mut Harness<Widgets>, track: Handle<TrackBar<()>>) {
    h.render();
    hover(h, track);
    press(h, track);
    h.ui()[track].set_enabled(false);
    h.render();
    h.ui()[track].set_enabled(true);
}

fn capture_widgets(h: &mut Harness<Widgets>) {
    let hot_button = h.app().hot_button;
    let pressed_button = h.app().pressed_button;
    let focused_button = h.app().focused_button;
    let check_plain = h.app().check_plain;
    let check_hot = h.app().check_hot;
    let check_pressed = h.app().check_pressed;
    let radio_hot = h.app().radio_hot;
    let radio_pressed = h.app().radio_pressed;
    let edit = h.app().edit;
    let list = h.app().list;
    let list_view = h.app().list_view;
    let combo = h.app().combo;
    let tree_handle = h.app().tree;
    let header = h.app().header;
    let pages = h.app().pages;
    let tabs = h.app().tabs;
    let toolbar = h.app().toolbar;
    let vertical_scroll = h.app().vertical_scroll;
    let horizontal_scroll = h.app().horizontal_scroll;
    let trackbars = h.app().trackbars;
    let spin = h.app().spin;
    let grid = h.app().grid;
    let form = h.app().form;

    h.render();
    hover(h, hot_button);
    press(h, pressed_button);
    h.focus_widget(focused_button);
    h.render();

    // The spin edit's field and both buddy states.
    h.focus_widget(spin);
    h.render();
    let spin_rect = h.widget_rect(spin).expect("the spin is shown");
    let buddy_x = spin_rect.right() - 2 - 16 + 8;
    h.pointer_move(Point::new(buddy_x, spin_rect.y + 5));
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_up();
    h.pointer_move(Point::new(buddy_x, spin_rect.y + 15));
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_up();
    h.ui()[spin].set_enabled(false);
    h.render();
    h.ui()[spin].set_enabled(true);
    h.render();

    // Check boxes and radios in every combination: normal, hot, pressed and disabled.
    hover(h, check_plain);
    press(h, check_pressed);
    hover(h, check_hot);
    press(h, check_hot);
    hover(h, radio_hot);
    press(h, radio_pressed);
    h.ui()[radio_hot].set_checked(true);
    h.render();
    hover(h, radio_hot);
    press(h, radio_hot);
    h.ui()[radio_hot].set_enabled(false);
    h.render();
    h.ui()[radio_hot].set_enabled(true);
    h.ui()[radio_hot].set_checked(false);
    h.ui()[radio_pressed].set_enabled(false);
    h.render();
    h.ui()[radio_pressed].set_enabled(true);

    h.ui()[edit].set_selection(0, 4);
    h.focus_widget(edit);
    h.render();

    // The header's hot and pressed states use a point inside its first column.
    let header_rect = h.widget_rect(header).expect("the header is shown");
    let item = Point::new(header_rect.x + 40, header_rect.y + 9);
    h.pointer_move(item);
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_move(Point::new(item.x, header_rect.bottom() + 20));
    h.pointer_up();
    h.render();

    // Tabs: first, middle and last in Normal, Hot and Selected. Pointer states first, before
    // any menu opens a popup window over them.
    let page_rect = h.widget_rect(pages).expect("the pages are shown");
    h.pointer_move(Point::new(page_rect.x + 55, page_rect.y + 8));
    h.render();
    h.pointer_move(Point::new(page_rect.x + 110, page_rect.y + 8));
    h.render();
    h.ui()[pages].set_selected_index(1);
    h.render();
    h.pointer_move(Point::new(page_rect.x + 20, page_rect.y + 8));
    h.render();
    h.ui()[pages].set_selected_index(2);
    h.render();
    let tab_rect = h.widget_rect(tabs).expect("the tabs are shown");
    h.pointer_move(Point::new(tab_rect.x + 55, tab_rect.y + 8));
    h.render();
    h.pointer_move(Point::new(tab_rect.x + 130, tab_rect.y + 8));
    h.render();

    // Toolbar: hot, pressed and checked buttons plus the drop-down arrow.
    let toolbar_rect = h.widget_rect(toolbar).expect("the toolbar is shown");
    h.pointer_move(Point::new(toolbar_rect.x + 25, toolbar_rect.y + 14));
    h.render();
    h.pointer_move(Point::new(toolbar_rect.x + 75, toolbar_rect.y + 14));
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_move(Point::new(toolbar_rect.x + 25, toolbar_rect.y + 60));
    h.pointer_up();
    h.render();

    // Scroll bars: both tracks, all four arrows, transparent/pointed thumbs and grippers.
    let scroll = h
        .widget_rect(vertical_scroll)
        .expect("the scroll bar is shown");
    h.pointer_move(Point::new(scroll.x + 8, scroll.y + 45));
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_move(Point::new(scroll.right() + 20, scroll.y));
    h.pointer_up();
    for y in [8, scroll.height - 8] {
        h.pointer_move(Point::new(scroll.x + 8, scroll.y + y));
        h.render();
        h.pointer_down();
        h.render();
        h.pointer_move(Point::new(scroll.right() + 20, scroll.y));
        h.pointer_up();
    }
    h.ui()[vertical_scroll].set_enabled(false);
    h.render();
    h.ui()[vertical_scroll].set_enabled(true);

    let scroll = h
        .widget_rect(horizontal_scroll)
        .expect("the scroll bar is shown");
    h.pointer_move(Point::new(scroll.x + 50, scroll.y + 8));
    h.render();
    h.pointer_down();
    h.render();
    h.pointer_move(Point::new(scroll.x, scroll.bottom() + 20));
    h.pointer_up();
    for x in [8, scroll.width - 8] {
        h.pointer_move(Point::new(scroll.x + x, scroll.y + 8));
        h.render();
        h.pointer_down();
        h.render();
        h.pointer_move(Point::new(scroll.x, scroll.bottom() + 20));
        h.pointer_up();
    }
    h.ui()[horizontal_scroll].set_enabled(false);
    h.render();
    h.ui()[horizontal_scroll].set_enabled(true);

    for track in trackbars {
        drive_trackbar(h, track);
    }

    // Property grid: the normal painting (drop buttons and the ellipsis button), the inline
    // text editor's field and an open drop-down's list.
    h.render();
    h.focus_widget(grid);
    h.ui()[grid].set_selected(PropertyId::new(0));
    h.press_key(Key::Enter, Modifiers::NONE);
    h.render();
    h.press_key(Key::Escape, Modifiers::NONE);
    h.ui()[grid].set_selected(PropertyId::new(2));
    h.press_key(Key::Down, Modifiers::ALT);
    h.render();
    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();
    h.ui()[grid].set_selected(PropertyId::new(4));
    h.press_key(Key::Down, Modifiers::ALT);
    h.render();
    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();

    // Combo box field and drop button: normal, hot, pressed and disabled.
    let combo = h.widget_rect(combo).expect("the combo is shown");
    h.pointer_move(Point::new(combo.x + 20, combo.y + combo.height / 2));
    h.render();
    let button = bevel::Point::new(combo.right() - 8, combo.y + combo.height / 2);
    h.pointer_move(button);
    h.render();
    h.pointer_down();
    h.render();
    // A drop-down list opens on the press; Escape closes it again so no popup is left to
    // intercept the later pointer tests.
    h.press_key(Key::Escape, Modifiers::NONE);
    h.pointer_move(Point::new(combo.x - 20, combo.y));
    h.pointer_up();
    h.render();

    // Menus: the bar's hot item, a popup, a hot row, checked/radio marks in both states, a
    // separator and a submenu arrow.
    h.press_key(Key::Char('v'), Modifiers::ALT);
    h.render();
    // Down twice reaches the checked radio item (Large Icons): its mark is hot there, and
    // the checked check-box item above it is normal.
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.render();
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    h.render();
    h.press_key(Key::Escape, Modifiers::NONE);
    h.press_key(Key::Escape, Modifiers::NONE);
    h.render();

    // Lists: a selected row and a disabled field.
    h.focus_widget(list);
    h.render();
    h.ui()[list_view].set_selected(Some(0));
    h.render();

    // Tree: closed, open, selected and the dotted line.
    let root = h.ui()[tree_handle].add_root(TreeNode::new("Root").has_children(true));
    h.ui()[tree_handle]
        .add_child(root, TreeNode::new("Child one"))
        .expect("the root takes children");
    h.ui()[tree_handle]
        .add_child(root, TreeNode::new("Child two"))
        .expect("the root takes children");
    h.ui()[tree_handle].set_selected(Some(root));
    h.render();
    h.ui()[tree_handle].expand(root);
    h.render();
    h.ui()[tree_handle].collapse(root);
    h.render();

    // Both sort arrows.
    h.ui()[header].set_sort_indicator(Some((0, false)));
    h.render();
    h.ui()[header].set_sort_indicator(Some((0, true)));
    h.render();

    // Status bar grip and the anchored label keep the form's resize path exercised.
    h.render();
    let outer = h.form_rect(form).expect("the form is shown");
    let corner = Point::new(outer.right() - 2, outer.bottom() - 2);
    h.drag(corner, corner + Point::new(20, 20));
    h.render();
}

struct Frames;

impl Application for Frames {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        Frames
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// The caption's button rectangles for the active theme, as `FrameLayout` computes them.
fn caption_buttons(h: &mut Harness<Frames>, form: bevel::FormId) -> (Rect, Rect, Rect) {
    let outer = h.form_rect(form).expect("the form is shown");
    let metrics = *h.ui().theme().expect("a theme").metrics();
    let width = metrics.caption_button_width;
    let height = metrics.caption_button_height;
    let top = metrics.caption_button_top;
    let right = metrics.caption_button_right;
    let gap = metrics.caption_button_gap;
    let close = Rect::new(outer.right() - right - width, outer.y + top, width, height);
    let middle = close.translate(Point::new(-(gap + width), 0));
    let left = middle.translate(Point::new(-(gap + width), 0));
    (left, middle, close)
}

fn hover_rect(h: &mut Harness<Frames>, rect: Rect) {
    h.pointer_move(centre(rect));
    h.render();
}

fn press_rect(h: &mut Harness<Frames>, rect: Rect) {
    let point = centre(rect);
    h.pointer_move(point);
    h.pointer_down();
    h.render();
    h.pointer_move(Point::new(rect.right() + 30, rect.bottom() + 30));
    h.pointer_up();
    h.render();
}

fn capture_frames(h: &mut Harness<Frames>) {
    let back = h
        .ui()
        .form()
        .caption("Back")
        .position(320, 40)
        .size(200, 140)
        .id();
    let front = h
        .ui()
        .form()
        .caption("Front")
        .position(20, 20)
        .size(270, 180)
        .id();
    h.render();
    // The back window's inactive caption.
    let back_rect = h.form_rect(back).expect("the back form is shown");
    h.click(Point::new(back_rect.x + 40, back_rect.y + 10));
    h.render();

    // The front window: minimize, maximize and close in normal, hot, pressed and disabled
    // (close only: the others are never disabled), then the restore button.
    let (min, max, close) = caption_buttons(h, front);
    hover_rect(h, min);
    press_rect(h, min);
    hover_rect(h, max);
    press_rect(h, max);
    hover_rect(h, close);
    press_rect(h, close);

    // Maximize by clicking the maximize button (a press that lets go elsewhere does not
    // click), paint the restore button, then restore the same way.
    h.click(centre(max));
    h.render();
    let (_, restore, _) = caption_buttons(h, front);
    hover_rect(h, restore);
    press_rect(h, restore);
    h.click(centre(restore));
    h.render();

    // Fixed dialogs: one with help, one without, and an inactive one behind.
    let fixed = h
        .ui()
        .form()
        .caption("Fixed")
        .position(20, 220)
        .size(260, 160)
        .border(bevel::BorderStyle::Dialog)
        .help(true)
        .id();
    let other = h
        .ui()
        .form()
        .caption("Other fixed")
        .position(300, 220)
        .size(220, 140)
        .border(bevel::BorderStyle::Dialog)
        .id();
    h.render();
    let other_rect = h.form_rect(other).expect("the other dialog is shown");
    h.click(Point::new(other_rect.x + 40, other_rect.y + 10));
    h.render();

    let metrics = *h.ui().theme().expect("a theme").metrics();
    let outer = h.form_rect(fixed).expect("the dialog is shown");
    let width = metrics.caption_button_width;
    let height = metrics.caption_button_height;
    let top = metrics.fixed_caption_button_top;
    let right = metrics.fixed_caption_button_right;
    let close = Rect::new(outer.right() - right - width, outer.y + top, width, height);
    let help = close.translate(Point::new(-2 - width, 0));
    h.click(Point::new(outer.x + 40, outer.y + 10));
    h.render();
    hover_rect(h, help);
    press_rect(h, help);
    hover_rect(h, close);
    press_rect(h, close);
    let other_rect = h.form_rect(other).expect("the other dialog is shown");
    h.click(Point::new(other_rect.x + 40, other_rect.y + 10));
    h.render();
}

struct Dialogs;

impl Application for Dialogs {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        register_fonts(ui);
        Dialogs
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn capture_message_box(h: &mut Harness<Dialogs>) {
    let owner = h
        .ui()
        .form()
        .caption("Owner")
        .position(10, 10)
        .size(400, 260)
        .id();
    h.render();
    // A modal box whose close button is disabled asks for `Window.CloseButtonSingle.Disabled`
    // (and `Window.CloseButton.Disabled` where XP resolves the name).
    h.ui().message_dialog(
        owner,
        "Coverage.",
        "Message",
        bevel::MessageIcon::None,
        bevel::MessageButtons::YesNo,
        |_| (),
    );
    h.render();
}

/// The parts that a widget may ask for even though no theme is expected to have them. A
/// deliberate Classic fallback belongs here with a comment; the list is empty today.
const PART_FALLBACKS: &[&str] = &[
    // Vista separates its icon/check gutter with an etched line; XP's menus have no gutter
    // line, and `paint_popup` draws it only when the active theme defines the part.
    "Menu.Gutter.Normal",
    // XP Explorer has no hot row in Details view; ListView draws it only when the theme
    // defines the part (Vista's Aero Basic pale-blue hot cell).
    "ListView.Item.Hot",
];

#[test]
fn every_part_a_widget_requests_exists_in_xp_and_vista() {
    let xp = Theme::try_xp().expect("the embedded XP theme loads");
    let vista = Theme::try_vista().expect("the embedded Vista theme loads");

    let ((), names) = record_requests(|| {
        let mut widgets = Harness::<Widgets>::new(820, 600).expect("a GPU adapter");
        widgets.ui().set_theme(Theme::try_xp().expect("XP"));
        capture_widgets(&mut widgets);
        widgets.ui().set_theme(Theme::try_vista().expect("Vista"));
        capture_widgets(&mut widgets);

        let mut frames = Harness::<Frames>::new(560, 420).expect("a GPU adapter");
        frames.ui().set_theme(Theme::try_xp().expect("XP"));
        capture_frames(&mut frames);
        frames.ui().set_theme(Theme::try_vista().expect("Vista"));
        capture_frames(&mut frames);

        let mut dialogs = Harness::<Dialogs>::new(460, 320).expect("a GPU adapter");
        dialogs.ui().set_theme(Theme::try_xp().expect("XP"));
        capture_message_box(&mut dialogs);
        dialogs.ui().set_theme(Theme::try_vista().expect("Vista"));
        capture_message_box(&mut dialogs);
    });

    assert!(
        names.len() > 80,
        "only {} part names were recorded; the sheet is not exercising the widgets",
        names.len()
    );

    let mut missing = Vec::new();
    for name in &names {
        for (label, theme) in [("XP", &xp), ("Vista", &vista)] {
            if theme.resolve(name).is_none() && !PART_FALLBACKS.contains(&name.as_str()) {
                missing.push(format!("{label} lacks {name}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "widgets ask for parts the themes do not define (add art or an explicit fallback):\n  {}",
        missing.join("\n  ")
    );

    // The recorder must have caught the names whose absence would hurt most.
    for name in [
        "Button.PushButton.Hot",
        "Button.CheckBox.CheckedNormal",
        "ScrollBar.ThumbVert.Pressed",
        "TrackBar.ThumbLeft.Hot",
        "Window.CaptionFixed.Inactive",
        "Window.CloseButtonSingle.Disabled",
    ] {
        assert!(
            names.iter().any(|recorded| recorded == name),
            "{name} was not requested; the coverage sheet missed a state"
        );
    }
}
