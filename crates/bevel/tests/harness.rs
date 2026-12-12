//! End-to-end tests through `bevel::testing::Harness`: simulated input goes through the same
//! hit testing and dispatch as real windows, and frames are compared with snapshots in
//! `tests/snapshots` (`BEVEL_UPDATE_SNAPSHOTS=1` to accept changes).

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Anchors, Application, Button, Font, FormId, Handle, Label, Point, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Ok,
    Cancel,
    Close,
}

struct Dialog {
    form: FormId,
    status: Handle<Label>,
    ok: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for Dialog {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Dialog")
            .position(10, 10)
            .size(260, 140)
            .on_close(Msg::Close);
        let status = form.add(Label::new("&Status: ready").bounds(8, 8, 200, 13));
        let ok = form.add(
            Button::new("OK")
                .bounds(92, 80, 75, 23)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .default(true)
                .on_click(Msg::Ok),
        );
        form.add(
            Button::new("Cancel")
                .bounds(172, 80, 75, 23)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Cancel),
        );
        form.add(
            Button::new("&Help")
                .bounds(8, 80, 75, 23)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .enabled(false),
        );
        let form = form.id();
        Dialog {
            form,
            status,
            ok,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        let text = match message {
            Msg::Ok => "OK clicked",
            Msg::Cancel => "Cancel clicked",
            Msg::Close => "close requested",
        };
        ui[self.status].set_caption(text);
        self.log.push(message);
    }
}

fn harness() -> Harness<Dialog> {
    Harness::new(320, 200).expect("a GPU adapter (or a software one)")
}

#[test]
fn renders_the_classic_look() {
    let mut harness = harness();
    harness.assert_snapshot("dialog");
}

#[test]
fn clicking_a_button_sends_its_message() {
    let mut harness = harness();
    let ok = harness.app().ok;
    harness.click_widget(ok);
    harness.click_widget(ok);
    assert_eq!(harness.app().log, [Msg::Ok, Msg::Ok]);
    let status = harness.app().status;
    assert_eq!(harness.ui()[status].caption(), "OK clicked");
    // The clicked button has the focus: dotted rectangle.
    harness.assert_snapshot("dialog_after_ok");
}

#[test]
fn dragging_off_a_button_cancels_the_click() {
    let mut harness = harness();
    let ok = harness.app().ok;
    let rect = harness.widget_rect(ok).unwrap();
    let inside = Point::new(rect.x + 10, rect.y + 10);
    harness.pointer_move(inside);
    harness.pointer_down();
    harness.assert_snapshot("button_pushed");
    harness.pointer_move(Point::new(rect.x - 30, rect.y + 10));
    harness.pointer_up();
    assert!(harness.app().log.is_empty());
}

#[test]
fn disabled_buttons_ignore_clicks() {
    let mut harness = harness();
    let form = harness.app().form;
    let outer = harness.form_rect(form).unwrap();
    // The Help button: client origin is (outer + 4, outer + 4 + 18 + 1).
    harness.click(Point::new(outer.x + 4 + 40, outer.y + 23 + 90));
    assert!(harness.app().log.is_empty());
}

#[test]
fn anchored_widgets_follow_a_resize() {
    let mut harness = harness();
    let form = harness.app().form;
    let ok = harness.app().ok;
    let before = harness.widget_rect(ok).unwrap();
    let outer = harness.form_rect(form).unwrap();
    // Drag the bottom-right corner 40 px right and 30 px down.
    let corner = Point::new(outer.right() - 1, outer.bottom() - 1);
    harness.drag(corner, Point::new(corner.x + 40, corner.y + 30));
    assert_eq!(
        harness.form_rect(form).unwrap().size().width,
        outer.width + 40
    );
    let after = harness.widget_rect(ok).unwrap();
    assert_eq!((after.x, after.y), (before.x + 40, before.y + 30));
    harness.assert_snapshot("dialog_resized");
}

#[test]
fn caption_drag_moves_the_window() {
    let mut harness = harness();
    let form = harness.app().form;
    let outer = harness.form_rect(form).unwrap();
    let grab = Point::new(outer.x + 60, outer.y + 10);
    harness.drag(grab, Point::new(grab.x + 25, grab.y + 15));
    let moved = harness.form_rect(form).unwrap();
    assert_eq!((moved.x, moved.y), (outer.x + 25, outer.y + 15));
}

#[test]
fn close_button_sends_the_close_message() {
    let mut harness = harness();
    let form = harness.app().form;
    let outer = harness.form_rect(form).unwrap();
    // The close button sits 2 px inside the caption's right edge, 2 px down.
    harness.click(Point::new(outer.right() - 4 - 2 - 8, outer.y + 4 + 2 + 7));
    assert_eq!(harness.app().log, [Msg::Close]);
}

#[test]
fn maximize_fills_the_desktop() {
    let mut harness = harness();
    let form = harness.app().form;
    let outer = harness.form_rect(form).unwrap();
    // Maximize is left of close, with a 2 px gap.
    harness.click(Point::new(
        outer.right() - 4 - 2 - 16 - 2 - 8,
        outer.y + 4 + 2 + 7,
    ));
    let maximized = harness.form_rect(form).unwrap();
    assert_eq!((maximized.width, maximized.height), (320, 200));
    harness.assert_snapshot("dialog_maximized");
}

#[test]
fn scale_two_doubles_every_pixel() {
    let mut one = harness();
    let mut two = Harness::<Dialog>::with_scale(320, 200, 2).unwrap();
    let (small, large) = (one.render(), two.render());
    assert_eq!((large.width, large.height), (640, 400));
    for (x, y) in [(15, 15), (20, 22), (120, 112), (40, 30)] {
        let expected = small.pixel(x, y);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let actual = large.pixel(2 * x + dx, 2 * y + dy);
            // Gradients are sampled at twice as many points, so allow rounding differences.
            let close = actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2);
            assert!(close, "({x}, {y}): {actual:?}, expected {expected:?}");
        }
    }
}
