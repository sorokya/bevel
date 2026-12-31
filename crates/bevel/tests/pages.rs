//! Page controls, tab controls, splitters and scroll boxes: their look in both schemes,
//! switching pages by click, arrow keys, Ctrl+Tab and accelerators, splitter drags and
//! scrolling.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Align, Application, Button, CheckBox, Edit, Handle, Key, Label, ListBox, Modifiers,
    PageControl, Panel, Point, Scheme, ScrollBox, Splitter, TabControl, TabSheet, Ui,
    testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    ..Modifiers::NONE
};

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Page(usize),
    Tab(usize),
}

struct Pages {
    log: Vec<Msg>,
    pages: Handle<PageControl<Msg>>,
    general: Handle<TabSheet>,
    settings: Handle<TabSheet>,
    name: Handle<Edit<Msg>>,
    apply: Handle<Button<Msg>>,
    tabs: Handle<TabControl<Msg>>,
}

impl Application for Pages {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Pages").position(4, 4).size(420, 330);
        let pages = form.add(
            PageControl::new()
                .bounds(8, 8, 289, 193)
                .on_change(Msg::Page),
        );
        let general = form.add_to(pages, TabSheet::new("&General"));
        form.add_to(general, Label::new("&Name:").bounds(8, 12, 40, 13));
        let name = form.add_to(general, Edit::new("Untitled").bounds(56, 8, 121, 21));
        form.add_to(general, CheckBox::new("&Read only").bounds(8, 40, 97, 17));
        let settings = form.add_to(pages, TabSheet::new("&Settings"));
        let apply = form.add_to(settings, Button::new("A&pply").bounds(8, 8, 75, 25));
        form.add_to(pages, TabSheet::new("Ad&vanced"));
        let tabs = form.add(
            TabControl::new()
                .bounds(8, 208, 289, 80)
                .tabs(["One", "Two", "&Three"])
                .on_change(Msg::Tab),
        );
        form.add_to(tabs, Label::new("Tab contents").bounds(12, 32, 100, 13));
        Self {
            log: Vec::new(),
            pages,
            general,
            settings,
            name,
            apply,
            tabs,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Pages> {
    Harness::new(440, 350).expect("a GPU adapter")
}

#[test]
fn renders_in_both_schemes() {
    let mut h = harness();
    h.assert_snapshot("pages_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("pages_classic");
}

#[test]
fn only_the_active_page_shows() {
    let mut h = harness();
    let (general, settings) = (h.app().general, h.app().settings);
    assert!(h.widget_rect(general).is_some());
    assert!(h.ui()[general].is_visible());
    assert!(!h.ui()[settings].is_visible());
    let pages = h.widget_rect(h.app().pages).unwrap();
    // The page area: 4 px inside the frame, which starts below the 20 px of tabs.
    let sheet = h.widget_rect(general).unwrap();
    assert_eq!(sheet.origin(), pages.origin() + Point::new(4, 24));
    assert_eq!(sheet.width, pages.width - 8);
}

#[test]
fn clicking_a_tab_shows_its_page() {
    let mut h = harness();
    let pages = h.widget_rect(h.app().pages).unwrap();
    // "&General" is the first tab; "&Settings" comes after it.
    h.click(Point::new(pages.x + 70, pages.y + 10));
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        1
    );
    assert_eq!(h.app().log, [Msg::Page(1)]);
    assert!({
        let w = h.app().settings;
        h.ui()[w].is_visible()
    });
    assert!(!{
        let w = h.app().general;
        h.ui()[w].is_visible()
    });
    h.assert_snapshot("pages_second");
    // The page control has the focus: arrows move between tabs.
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        2
    );
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        2,
        "no wrapping"
    );
    h.assert_snapshot("pages_focused");
}

#[test]
fn ctrl_tab_cycles_pages_from_inside_them() {
    let mut h = harness();
    let name = h.app().name;
    h.focus_widget(name);
    h.press_key(Key::Tab, CTRL);
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        1
    );
    // The focus moves to the new page's first control.
    assert!(h.has_focus(h.app().apply));
    h.press_key(
        Key::Tab,
        Modifiers {
            shift: true,
            ..CTRL
        },
    );
    h.press_key(
        Key::Tab,
        Modifiers {
            shift: true,
            ..CTRL
        },
    );
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        2,
        "wraps around"
    );
    assert_eq!(h.app().log, [Msg::Page(1), Msg::Page(0), Msg::Page(2)]);
}

#[test]
fn accelerators_pick_tabs() {
    let mut h = harness();
    h.press_key(
        Key::Char('s'),
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(
        {
            let w = h.app().pages;
            h.ui()[w].selected_index()
        },
        1
    );
    assert!(h.has_focus(h.app().pages));
    h.press_key(
        Key::Char('t'),
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    assert_eq!(
        {
            let w = h.app().tabs;
            h.ui()[w].selected_index()
        },
        2
    );
    assert!(h.has_focus(h.app().tabs));
    assert_eq!(h.app().log, [Msg::Page(1), Msg::Tab(2)]);
}

#[test]
fn the_app_can_switch_pages() {
    let mut h = harness();
    let pages = h.app().pages;
    h.ui()[pages].set_selected_index(1);
    h.render();
    assert!({
        let w = h.app().settings;
        h.ui()[w].is_visible()
    });
    assert!(h.widget_rect(h.app().apply).is_some());
    assert!(h.app().log.is_empty());
}

// Splitters and scroll boxes.

struct Split {
    left: Handle<ListBox<()>>,
    splitter: Handle<Splitter>,
    scroll: Handle<ScrollBox>,
    last: Handle<Button<()>>,
}

impl Application for Split {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Split").position(4, 4).size(400, 260);
        let left = form.add(
            ListBox::new()
                .items((1..=20).map(|i| format!("Item {i}")))
                .bounds(0, 0, 120, 100)
                .align(Align::Left),
        );
        let splitter = form.add(Splitter::new());
        let scroll = form.add(ScrollBox::new().align(Align::Client));
        let mut last = None;
        for i in 0..8 {
            form.add_to(
                scroll,
                Panel::new().with_caption(format!("Panel {i}")).bounds(
                    8 + i * 30,
                    8 + i * 40,
                    150,
                    33,
                ),
            );
            last = Some(form.add_to(
                scroll,
                Button::new(format!("Button {i}")).bounds(170 + i * 30, 12 + i * 40, 75, 25),
            ));
        }
        Self {
            left,
            splitter,
            scroll,
            last: last.unwrap(),
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn split() -> Harness<Split> {
    Harness::new(420, 280).expect("a GPU adapter")
}

#[test]
fn splitter_and_scroll_box_render() {
    let mut h = split();
    h.assert_snapshot("split_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("split_classic");
}

#[test]
fn dragging_the_splitter_resizes_its_neighbor() {
    let mut h = split();
    let bar = h.widget_rect(h.app().splitter).unwrap();
    assert_eq!(bar.width, 3);
    assert_eq!(bar.x, h.widget_rect(h.app().left).unwrap().right());
    let from = Point::new(bar.x + 1, bar.y + 50);
    h.pointer_move(from);
    h.pointer_down();
    h.pointer_move(from + Point::new(60, 0));
    // While dragging, only the dithered bar moves.
    assert_eq!(h.widget_rect(h.app().left).unwrap().width, 120);
    h.assert_snapshot("split_dragging");
    h.pointer_up();
    assert_eq!(h.widget_rect(h.app().left).unwrap().width, 180);
    // Esc cancels a drag.
    let bar = h.widget_rect(h.app().splitter).unwrap();
    let from = Point::new(bar.x + 1, bar.y + 50);
    h.pointer_move(from);
    h.pointer_down();
    h.pointer_move(from + Point::new(-50, 0));
    h.press_key(Key::Escape, Modifiers::NONE);
    h.pointer_up();
    assert_eq!(h.widget_rect(h.app().left).unwrap().width, 180);
    // It stops at the minimum size of the client-aligned scroll box (30)...
    h.drag(from, Point::new(1000, from.y));
    let form = h.widget_rect(h.app().scroll).unwrap();
    assert_eq!(form.width, 30);
    // ...and below its own minimum the list collapses (AutoSnap).
    let bar = h.widget_rect(h.app().splitter).unwrap();
    h.drag(
        Point::new(bar.x + 1, bar.y + 50),
        Point::new(20, bar.y + 50),
    );
    assert_eq!(h.widget_rect(h.app().left).unwrap().width, 0);
}

#[test]
fn the_scroll_box_scrolls_its_children() {
    let mut h = split();
    let scroll = h.app().scroll;
    let before = h.widget_rect(h.app().last).unwrap();
    let r = h.widget_rect(scroll).unwrap();
    h.wheel(Point::new(r.x + 50, r.y + 50), -2);
    assert_eq!(h.ui()[scroll].scroll_position(), Point::new(0, 48));
    let after = h.widget_rect(h.app().last).unwrap();
    assert_eq!(after.y, before.y - 48);
    // The horizontal wheel (a tilt wheel or a sideways swipe) scrolls sideways.
    h.hwheel(Point::new(r.x + 50, r.y + 50), 1);
    assert_eq!(h.ui()[scroll].scroll_position(), Point::new(24, 48));
    h.hwheel(Point::new(r.x + 50, r.y + 50), -1);
    assert_eq!(h.ui()[scroll].scroll_position(), Point::new(0, 48));
    h.ui()[scroll].set_scroll_position(Point::new(1000, 1000));
    h.render();
    let end = h.ui()[scroll].scroll_position();
    // At the end, the content's bottom-right is at the client area's: the last button's
    // right edge, and 4 px below its bottom, the last panel's.
    let last = h.widget_rect(h.app().last).unwrap();
    assert_eq!(last.bottom() + 4, r.bottom() - 2 - 16);
    assert_eq!(last.right(), r.right() - 2 - 16);
    assert!(end.x > 0 && end.y > 0);
    h.assert_snapshot("scroll_box_end");
}

#[test]
fn focusing_a_child_scrolls_it_into_view() {
    let mut h = split();
    let scroll = h.app().scroll;
    let last = h.app().last;
    h.focus_widget(last);
    h.render();
    let r = h.widget_rect(scroll).unwrap();
    let button = h.widget_rect(last).unwrap();
    // Its bottom-right corner is now at the client area's.
    assert_eq!(button.bottom(), r.bottom() - 2 - 16);
    assert_eq!(button.right(), r.right() - 2 - 16);
    // Tab back to the list and on to the first button: the box scrolls back.
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Tab, Modifiers::NONE);
    h.render();
    let first = h.ui()[scroll].scroll_position();
    assert!(first.y < 40, "{first:?}");
}
