//! Focus-change messages and the focused/hovered queries (small app-facing APIs).

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Edit, Handle, Key, Modifiers, Point, Ui, WidgetId, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    Focus(Option<WidgetId>, Option<WidgetId>),
}

struct FocusApp {
    first: Handle<Edit<Msg>>,
    second: Handle<Edit<Msg>>,
    button: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for FocusApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Focus")
            .position(0, 0)
            .size(260, 150)
            .on_focus_change(Msg::Focus);
        let first = form.add(Edit::new("one").bounds(10, 10, 160, 21));
        let second = form.add(Edit::new("two").bounds(10, 40, 160, 21));
        let button = form.add(Button::new("&Go").bounds(10, 72, 75, 23));
        FocusApp {
            first,
            second,
            button,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

#[test]
fn tab_and_click_send_focus_change_and_focused_tracks_it() {
    let mut h = Harness::<FocusApp>::new(280, 180).expect("a GPU adapter");
    let (first, second, button) = {
        let app = h.app();
        (app.first, app.second, app.button)
    };
    // The form's initial focus is programmatic: silent, but the query sees it.
    assert_eq!(h.ui().focused(), Some(first.id()));
    assert!(h.app().log.is_empty());

    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui().focused(), Some(second.id()));
    assert_eq!(
        h.app().log,
        [Msg::Focus(Some(first.id()), Some(second.id()))]
    );

    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui().focused(), Some(button.id()));
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Focus(Some(second.id()), Some(button.id())))
    );

    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(h.ui().focused(), Some(second.id()));
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Focus(Some(button.id()), Some(second.id())))
    );

    // Clicking another focusable widget reports the change; clicking the already-focused
    // widget stays quiet.
    let rect = h.widget_rect(first).unwrap();
    h.click(Point::new(rect.x + 20, rect.y + 10));
    assert_eq!(h.ui().focused(), Some(first.id()));
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Focus(Some(second.id()), Some(first.id())))
    );
    let count = h.app().log.len();
    h.click(Point::new(rect.x + 20, rect.y + 10));
    assert_eq!(h.app().log.len(), count);

    // A programmatic setter is silent and still updates the query.
    h.focus_widget(button);
    assert_eq!(h.ui().focused(), Some(button.id()));
    assert_eq!(h.app().log.len(), count);
}

#[test]
fn hovered_tracks_the_widget_under_the_pointer() {
    let mut h = Harness::<FocusApp>::new(280, 180).expect("a GPU adapter");
    let (first, second) = {
        let app = h.app();
        (app.first, app.second)
    };
    let rect = h.widget_rect(second).unwrap();
    let at = Point::new(rect.x + 20, rect.y + 10);
    h.pointer_move(at);
    assert_eq!(h.ui().hovered(), Some(second.id()));

    let rect = h.widget_rect(first).unwrap();
    h.pointer_move(Point::new(rect.x + 20, rect.y + 10));
    assert_eq!(h.ui().hovered(), Some(first.id()));

    // Empty form client area: no widget there.
    h.pointer_move(Point::new(220, 100));
    assert_eq!(h.ui().hovered(), None);

    h.pointer_move(at);
    assert_eq!(h.ui().hovered(), Some(second.id()));
    h.pointer_leave();
    assert_eq!(h.ui().hovered(), None);
}

#[test]
fn focused_has_caret_tracks_text_controls_not_buttons() {
    let mut h = Harness::<FocusApp>::new(280, 180).expect("a GPU adapter");
    let (first, button) = {
        let app = h.app();
        (app.first, app.button)
    };
    h.focus_widget(first);
    assert!(
        h.ui().focused_has_caret(),
        "a focused Edit has a text caret"
    );
    h.focus_widget(button);
    assert!(
        !h.ui().focused_has_caret(),
        "a focused Button does not have a text caret"
    );
}

struct AllFocusApp {
    first: Handle<Edit<Msg>>,
    button: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for AllFocusApp {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Focus All")
            .position(0, 0)
            .size(260, 150)
            .on_focus_change(Msg::Focus)
            .notify_programmatic_focus(true);
        let first = form.add(Edit::new("one").bounds(10, 10, 160, 21));
        let button = form.add(Button::new("&Go").bounds(10, 42, 75, 23));
        AllFocusApp {
            first,
            button,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

#[test]
fn opt_in_form_receives_programmatic_focus_changes() {
    let mut h = Harness::<AllFocusApp>::new(280, 180).expect("a GPU adapter");
    let (first, button) = {
        let app = h.app();
        (app.first, app.button)
    };
    let _ = first;
    h.focus_widget(button);
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Focus(Some(first.id()), Some(button.id()))),
        "programmatic focus sends the message when opted in"
    );
}
