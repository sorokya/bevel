//! Canvas: GDI-style drawing kept between repaints, and mouse and keyboard input as messages.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Canvas, Color, Cursor, EdgeStyle, GesturePhase, Handle, Image, Key,
    KeyboardCues, Modifiers, MouseButton, MouseEvent, MouseKind, Point, Rect, Scheme, ScrollSource,
    Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Mouse(MouseEvent),
    Key(Key),
    Ok,
}

struct App {
    log: Vec<Msg>,
    canvas: Handle<Canvas<Msg>>,
    input: Handle<Canvas<Msg>>,
}

/// An 8 × 8 checkerboard of 2-pixel squares, red and blue.
fn checker() -> Image {
    let mut rgba = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            let red = (x / 2 + y / 2) % 2 == 0;
            rgba.extend_from_slice(if red {
                &[0xff, 0, 0, 0xff]
            } else {
                &[0, 0, 0xff, 0xff]
            });
        }
    }
    Image::from_rgba(8, 8, rgba).unwrap()
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Canvas").position(4, 4).size(300, 230);
        let canvas = form.add(Canvas::new().bounds(8, 8, 200, 150));
        let input = form.add(
            Canvas::new()
                .bounds(216, 8, 64, 64)
                .color(Color::rgb(0xffffff))
                .focusable(true)
                .on_mouse(|event| Some(Msg::Mouse(event)))
                .on_key(|event| event.pressed.then_some(Msg::Key(event.key))),
        );
        form.add(
            Button::new("&OK")
                .bounds(216, 130, 64, 23)
                .on_click(Msg::Ok),
        );
        let mut app = Self {
            log: Vec::new(),
            canvas,
            input,
        };
        app.paint(ui);
        app
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

impl App {
    fn paint(&mut self, ui: &mut Ui<Msg>) {
        let face = ui.scheme().button_face;
        let text = ui.scheme().window_text;
        let image = checker();
        let label = ui.text_size("TextOut", false);
        ui[self.canvas].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 200, 150), Color::rgb(0xffffff));
            // A fan of lines from one point: every octant, end points left out.
            let center = Point::new(40, 40);
            for (dx, dy) in [
                (30, 0),
                (30, 12),
                (30, 30),
                (12, 30),
                (0, 30),
                (-12, 30),
                (-30, 30),
                (-30, 12),
                (-30, 0),
                (-30, -12),
                (-30, -30),
                (-12, -30),
                (0, -30),
                (12, -30),
                (30, -30),
                (30, -12),
            ] {
                d.line(center, center + Point::new(dx, dy), Color::rgb(0x000000));
            }
            d.rectangle(Rect::new(80, 10, 30, 20), Color::rgb(0x000080), face)
                .frame_rect(Rect::new(115, 10, 30, 20), Color::rgb(0x800000))
                .pixel(Point::new(150, 10), Color::rgb(0xff0000))
                .text(Point::new(80, 36), "TextOut", text)
                .bold_text(Point::new(80 + label.width + 4, 36), "Bold", text)
                .image(Point::new(80, 54), &image)
                .image_stretched(Rect::new(92, 54, 16, 16), &image)
                .image_part(Rect::new(112, 54, 8, 8), &image, Rect::new(0, 0, 4, 4))
                .edge(Rect::new(10, 80, 40, 24), EdgeStyle::Raised)
                .edge(Rect::new(54, 80, 40, 24), EdgeStyle::Sunken)
                .edge(Rect::new(98, 80, 40, 24), EdgeStyle::Etched)
                .edge(Rect::new(142, 80, 20, 24), EdgeStyle::RaisedThin)
                .edge(Rect::new(166, 80, 20, 24), EdgeStyle::SunkenThin)
                // Clipped: only the part inside both the clip and the canvas shows.
                .push_clip(Rect::new(10, 110, 30, 30))
                .fill_rect(Rect::new(0, 100, 60, 60), Color::rgb(0x008080))
                .pop_clip()
                // Partly outside the canvas: clipped to it.
                .fill_rect(Rect::new(180, 130, 40, 40), Color::rgb(0x808000));
        });
    }
}

fn harness() -> Harness<App> {
    Harness::<App>::new(310, 240).unwrap()
}

fn mouse(h: &Harness<App>) -> Vec<MouseEvent> {
    h.app()
        .log
        .iter()
        .filter_map(|m| match m {
            Msg::Mouse(event) => Some(*event),
            Msg::Key(_) | Msg::Ok => None,
        })
        .collect()
}

#[test]
fn drawing_renders_in_both_schemes() {
    let mut h = harness();
    h.assert_snapshot("canvas_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    // Edges follow the scheme; the rest is the app's colors.
    h.assert_snapshot("canvas_classic");
}

#[test]
fn the_drawing_stays_until_replaced() {
    let mut h = harness();
    let r = h.widget_rect(h.app().canvas).unwrap();
    let at = (r.x as u32 + 5, r.y as u32 + 140);
    assert_eq!(h.render().pixel(at.0, at.1), [0xff, 0xff, 0xff, 0xff]);
    let canvas = h.app().canvas;
    h.ui()[canvas].draw_more(|d| {
        d.fill_rect(Rect::new(0, 135, 10, 10), Color::rgb(0x00ff00));
    });
    assert_eq!(h.render().pixel(at.0, at.1), [0, 0xff, 0, 0xff]);
    h.ui()[canvas].clear();
    // Transparent: the form's face (Windows Standard's #d4d0c8) shows.
    assert_eq!(h.render().pixel(at.0, at.1), [0xd4, 0xd0, 0xc8, 0xff]);
}

#[test]
fn buttons_moves_and_capture() {
    let mut h = harness();
    let r = h.widget_rect(h.app().input).unwrap();
    h.pointer_move(r.origin() + Point::new(10, 20));
    h.pointer_down();
    // Held: moves outside the canvas (and the window) still come, in its coordinates.
    h.pointer_move(r.origin() + Point::new(-30, 100));
    h.pointer_up();
    let events = mouse(&h);
    let kinds: Vec<MouseKind> = events.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            MouseKind::Enter,
            MouseKind::Move,
            MouseKind::Down(MouseButton::Left),
            MouseKind::Move,
            MouseKind::Up(MouseButton::Left),
        ]
    );
    assert_eq!(events[2].position, Point::new(10, 20));
    assert!(events[2].buttons.left);
    assert_eq!(events[3].position, Point::new(-30, 100));
    assert!(events[3].buttons.left);
    assert!(events[4].buttons.is_empty());
}

#[test]
fn right_and_middle_buttons_and_the_wheel() {
    let mut h = harness();
    let r = h.widget_rect(h.app().input).unwrap();
    h.pointer_move(r.origin() + Point::new(5, 6));
    h.mouse_button(MouseButton::Right, true);
    h.mouse_button(MouseButton::Middle, true);
    h.mouse_button(MouseButton::Right, false);
    h.mouse_button(MouseButton::Middle, false);
    h.wheel(r.origin() + Point::new(5, 6), -1);
    // `wheel` moves the pointer there first.
    let kinds: Vec<MouseKind> = mouse(&h)
        .iter()
        .map(|e| e.kind)
        .filter(|kind| *kind != MouseKind::Move)
        .collect();
    assert_eq!(
        &kinds[1..],
        [
            MouseKind::Down(MouseButton::Right),
            MouseKind::Down(MouseButton::Middle),
            MouseKind::Up(MouseButton::Right),
            MouseKind::Up(MouseButton::Middle),
            MouseKind::Wheel(-3),
        ]
    );
    let wheel = *mouse(&h).last().unwrap();
    assert_eq!(wheel.position, Point::new(5, 6));
    // The horizontal wheel, and the keys held while turning either.
    h.hwheel(r.origin() + Point::new(5, 6), 1);
    assert_eq!(
        mouse(&h).last().unwrap().kind,
        MouseKind::HorizontalWheel(3)
    );
    h.hold(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    h.wheel(r.origin() + Point::new(5, 6), 1);
    let wheel = *mouse(&h).last().unwrap();
    assert_eq!(wheel.kind, MouseKind::Wheel(3));
    assert!(wheel.modifiers.ctrl && !wheel.modifiers.shift);
}

#[test]
fn shift_and_double_clicks() {
    let mut h = harness();
    let r = h.widget_rect(h.app().input).unwrap();
    h.hold_shift(true);
    h.double_click(r.origin() + Point::new(3, 3));
    h.hold_shift(false);
    let downs: Vec<MouseEvent> = mouse(&h)
        .into_iter()
        .filter(|e| e.kind == MouseKind::Down(MouseButton::Left))
        .collect();
    assert_eq!(downs.len(), 2);
    assert!(downs[0].modifiers.shift);
    assert_eq!(downs[1].clicks, 2);
}

#[test]
fn keys_reach_a_focused_canvas() {
    let mut h = harness();
    let r = h.widget_rect(h.app().input).unwrap();
    // The first tab stop has the focus to begin with; Tab moves it to OK, and then arrows
    // don't reach the canvas.
    assert!(h.has_focus(h.app().input));
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Left, Modifiers::NONE);
    assert!(!h.app().log.contains(&Msg::Key(Key::Left)));
    h.click(r.origin() + Point::new(2, 2));
    assert!(h.has_focus(h.app().input));
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Char('a'), Modifiers::NONE);
    assert!(h.app().log.contains(&Msg::Key(Key::Left)));
    assert!(h.app().log.contains(&Msg::Key(Key::Char('a'))));
    // Tab still moves the focus on.
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(!h.has_focus(h.app().input));
    // Alt+letter reaches the canvas and then the dialog's mnemonics, as WM_SYSCHAR does.
    h.click(r.origin() + Point::new(2, 2));
    h.press_key(Key::Char('o'), Modifiers::ALT);
    assert!(h.app().log.contains(&Msg::Key(Key::Char('o'))));
    assert_eq!(h.app().log.last(), Some(&Msg::Ok));
}

#[test]
fn focused_canvas_draws_a_focus_rectangle() {
    let mut h = harness();
    h.ui().set_keyboard_cues(KeyboardCues::Always);
    let input = h.app().input;
    assert!(h.has_focus(input));
    let r = h.widget_rect(input).expect("input rect");
    let image = h.render();
    // The dotted rectangle sits one pixel inside the widget, over the white fill.
    let top = (r.x + 1..r.right() - 1).any(|x| {
        let [red, green, blue, alpha] = image.pixel(x as u32, (r.y + 1) as u32);
        alpha > 0 && (red, green, blue) != (0xff, 0xff, 0xff)
    });
    assert!(top, "the focused canvas paints a visible dotted focus cue");
    // Moving focus to OK removes the cue.
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(!h.has_focus(input));
    let image = h.render();
    let top = (r.x + 1..r.right() - 1).any(|x| {
        let [red, green, blue, alpha] = image.pixel(x as u32, (r.y + 1) as u32);
        alpha > 0 && (red, green, blue) != (0xff, 0xff, 0xff)
    });
    assert!(!top, "the focus cue disappears when focus leaves");
}

#[test]
fn a_canvas_without_handlers_lets_clicks_through_to_nothing() {
    let mut h = harness();
    let r = h.widget_rect(h.app().canvas).unwrap();
    h.click(r.origin() + Point::new(5, 5));
    h.mouse_button(MouseButton::Right, true);
    h.mouse_button(MouseButton::Right, false);
    assert!(h.app().log.is_empty());
}

#[test]
fn smooth_pixel_scroll_and_pinch_reach_the_widget_under_the_pointer() {
    let mut h = harness();
    let input = h.app().input;
    let plain = h.app().canvas;
    let r = h.widget_rect(input).unwrap();
    let point = r.origin() + Point::new(5, 6);
    let plain_rect = h.widget_rect(plain).unwrap();
    let plain_point = plain_rect.origin() + Point::new(4, 4);

    // A canvas with no on_mouse handler does not receive the events.
    let before = mouse(&h).len();
    h.wheel_pixels(plain_point, 2.5, -1.25);
    h.pinch(plain_point, 0.25);
    assert_eq!(mouse(&h).len(), before);

    let before = mouse(&h).len();
    h.wheel_pixels(point, 1.25, -2.5);
    let events = mouse(&h);
    let smooth = events.last().expect("the smooth scroll event");
    assert_eq!(
        smooth.kind,
        MouseKind::WheelPixels {
            x: 1.25,
            y: -2.5,
            source: ScrollSource::Touchpad
        }
    );
    assert_eq!(smooth.position, Point::new(5, 6));
    assert!(
        !events[before..].iter().any(|event| matches!(
            event.kind,
            MouseKind::Wheel(_) | MouseKind::HorizontalWheel(_)
        )),
        "a smooth pixel delta is not also accumulated into wheel lines"
    );

    h.pinch(point, 0.125);
    let zoom = *mouse(&h).last().unwrap();
    assert_eq!(
        zoom.kind,
        MouseKind::Zoom {
            delta: 0.125,
            phase: GesturePhase::Moved
        }
    );
    h.pinch_gesture(point, 0.0, GesturePhase::Ended);
    assert_eq!(
        mouse(&h).last().unwrap().kind,
        MouseKind::Zoom {
            delta: 0.0,
            phase: GesturePhase::Ended
        }
    );

    h.hold(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    h.wheel_pixels(point, 0.75, 0.25);
    let smooth = *mouse(&h).last().unwrap();
    assert_eq!(
        smooth.kind,
        MouseKind::WheelPixels {
            x: 0.75,
            y: 0.25,
            source: ScrollSource::Touchpad
        }
    );
    assert!(smooth.modifiers.ctrl);
    h.hold(Modifiers::NONE);
}

#[test]
fn middle_and_right_drags_keep_capture_outside_the_widget_and_window() {
    for button in [MouseButton::Right, MouseButton::Middle] {
        let mut h = harness();
        let input = h.app().input;
        let r = h.widget_rect(input).unwrap();
        let start = r.origin() + Point::new(10, 10);
        let outside_widget = Point::new(r.x - 20, r.y + 5);
        let outside_window = Point::new(-30, -20);
        let before = mouse(&h).len();
        h.pointer_move(start);
        h.mouse_button(button, true);
        h.pointer_move(outside_widget);
        h.pointer_move(outside_window);
        h.pointer_leave();
        h.mouse_button(button, false);
        let events: Vec<MouseEvent> = mouse(&h)[before..].to_vec();
        assert!(
            events.iter().any(|event| {
                event.kind == MouseKind::Down(button)
                    && event.buttons.contains(button)
                    && event.position == Point::new(10, 10)
            }),
            "{button:?}: the press arrives"
        );
        assert!(
            events.iter().any(|event| {
                event.kind == MouseKind::Move
                    && event.buttons.contains(button)
                    && event.position == outside_widget - r.origin()
            }),
            "{button:?}: moves outside the widget keep arriving"
        );
        assert!(
            events.iter().any(|event| {
                event.kind == MouseKind::Move
                    && event.buttons.contains(button)
                    && event.position == outside_window - r.origin()
            }),
            "{button:?}: moves outside the window keep arriving"
        );
        assert!(
            events.iter().all(|event| event.kind != MouseKind::Leave),
            "{button:?}: capture suppresses Leave"
        );
        assert!(
            events
                .iter()
                .any(|event| { event.kind == MouseKind::Up(button) && event.buttons.is_empty() }),
            "{button:?}: the release arrives after the pointer left the window"
        );

        // The capture did not stick: pressing the same button over the plain canvas does
        // not deliver anything to the input canvas.
        let plain = h.app().canvas;
        let plain_rect = h.widget_rect(plain).unwrap();
        let before = mouse(&h).len();
        h.pointer_move(plain_rect.origin() + Point::new(4, 4));
        h.mouse_button(button, true);
        h.mouse_button(button, false);
        assert!(
            mouse(&h)[before..]
                .iter()
                .all(|event| event.kind != MouseKind::Down(button)),
            "{button:?}: release cleared the capture"
        );
    }
}

#[test]
fn modifier_state_reaches_buttons_wheels_and_gestures() {
    let mut h = harness();
    let input = h.app().input;
    let r = h.widget_rect(input).unwrap();
    let point = r.origin() + Point::new(5, 6);
    let held = Modifiers {
        shift: true,
        ctrl: true,
        alt: true,
        logo: true,
    };
    h.hold(held);
    h.pointer_move(point);
    h.mouse_button(MouseButton::Left, true);
    h.mouse_button(MouseButton::Left, false);
    h.mouse_button(MouseButton::Right, true);
    h.mouse_button(MouseButton::Right, false);
    h.mouse_button(MouseButton::Middle, true);
    h.mouse_button(MouseButton::Middle, false);
    h.wheel(point, 1);
    h.hwheel(point, 1);
    h.wheel_pixels(point, 1.0, -1.0);
    h.pinch(point, 0.5);
    h.hold(Modifiers::NONE);

    let events = mouse(&h);
    for kind in [
        MouseKind::Down(MouseButton::Left),
        MouseKind::Up(MouseButton::Left),
        MouseKind::Down(MouseButton::Right),
        MouseKind::Up(MouseButton::Right),
        MouseKind::Down(MouseButton::Middle),
        MouseKind::Up(MouseButton::Middle),
        MouseKind::Wheel(3),
        MouseKind::HorizontalWheel(3),
        MouseKind::WheelPixels {
            x: 1.0,
            y: -1.0,
            source: ScrollSource::Touchpad,
        },
        MouseKind::Zoom {
            delta: 0.5,
            phase: GesturePhase::Moved,
        },
    ] {
        let event = events
            .iter()
            .rev()
            .find(|event| event.kind == kind)
            .unwrap_or_else(|| panic!("missing {kind:?}"));
        assert_eq!(event.modifiers, held, "{kind:?} carries every modifier");
    }
}

#[test]
fn per_widget_cursor_shape_changes_at_runtime() {
    let mut h = harness();
    let input = h.app().input;
    let r = h.widget_rect(input).unwrap();
    h.pointer_move(r.origin() + Point::new(4, 4));
    h.render();
    assert_eq!(h.cursor(), Cursor::Arrow);

    for shape in [
        Cursor::Crosshair,
        Cursor::Move,
        Cursor::Grab,
        Cursor::Grabbing,
        Cursor::Hand,
    ] {
        h.ui()[input].set_cursor(shape);
        h.render();
        assert_eq!(h.cursor(), shape, "the cursor updates without a move");
    }

    let plain = h.app().canvas;
    let plain_rect = h.widget_rect(plain).unwrap();
    h.ui()[plain].set_cursor_shape(Cursor::Crosshair);
    h.pointer_move(plain_rect.origin() + Point::new(4, 4));
    h.render();
    assert_eq!(h.cursor(), Cursor::Crosshair);

    h.pointer_move(Point::new(r.x + r.width + 40, r.y + r.height + 20));
    h.render();
    assert_eq!(h.cursor(), Cursor::Arrow);
}

#[test]
fn hover_enter_and_leave_notifications_still_work() {
    let mut h = harness();
    let input = h.app().input;
    let r = h.widget_rect(input).unwrap();
    let before = mouse(&h).len();
    h.pointer_move(r.origin() + Point::new(3, 3));
    assert!(
        mouse(&h)[before..]
            .iter()
            .any(|event| event.kind == MouseKind::Enter),
        "the pointer entered the canvas"
    );
    let before = mouse(&h).len();
    h.pointer_move(Point::new(r.x + r.width + 30, r.y + 10));
    assert!(
        mouse(&h)[before..]
            .iter()
            .any(|event| event.kind == MouseKind::Leave),
        "moving to another widget sends Leave"
    );
    let before = mouse(&h).len();
    h.pointer_move(r.origin() + Point::new(3, 3));
    let before_leave = mouse(&h).len();
    h.pointer_leave();
    assert!(
        mouse(&h)[before_leave..]
            .iter()
            .any(|event| event.kind == MouseKind::Leave)
            && before != before_leave,
        "leaving the window sends Leave"
    );
}

#[test]
fn back_and_forward_side_buttons_reach_capturing_widgets() {
    let mut h = harness();
    let r = h.widget_rect(h.app().input).unwrap();
    h.pointer_move(r.origin() + Point::new(5, 6));
    h.mouse_button(MouseButton::Back, true);
    h.mouse_button(MouseButton::Back, false);
    h.mouse_button(MouseButton::Forward, true);
    h.mouse_button(MouseButton::Forward, false);
    let kinds: Vec<MouseKind> = mouse(&h)
        .iter()
        .map(|e| e.kind)
        .filter(|kind| *kind != MouseKind::Move)
        .collect();
    assert_eq!(
        &kinds[1..],
        [
            MouseKind::Down(MouseButton::Back),
            MouseKind::Up(MouseButton::Back),
            MouseKind::Down(MouseButton::Forward),
            MouseKind::Up(MouseButton::Forward),
        ]
    );
    let events = mouse(&h);
    let up = events
        .iter()
        .rev()
        .find(|event| event.kind == MouseKind::Up(MouseButton::Forward))
        .unwrap();
    assert!(up.buttons.is_empty());
}

#[test]
fn smooth_scroll_carries_its_platform_source() {
    let mut h = harness();
    let input = h.app().input;
    let r = h.widget_rect(input).unwrap();
    let point = r.origin() + Point::new(12, 34);
    h.wheel_pixels_from(point, 0.0, -4.0, ScrollSource::Wheel);
    assert_eq!(
        mouse(&h).last().unwrap().kind,
        MouseKind::WheelPixels {
            x: 0.0,
            y: -4.0,
            source: ScrollSource::Wheel
        }
    );
    h.wheel_pixels_from(point, 0.0, -4.0, ScrollSource::Touchpad);
    assert_eq!(
        mouse(&h).last().unwrap().kind,
        MouseKind::WheelPixels {
            x: 0.0,
            y: -4.0,
            source: ScrollSource::Touchpad,
        }
    );
}

#[test]
fn mouse_transparent_canvas_paints_but_passes_pointer_to_widget_beneath() {
    #[derive(Clone)]
    enum Msg {
        Below(MouseEvent),
    }
    struct PassApp {
        below: Handle<Canvas<Msg>>,
        overlay: Handle<Canvas<Msg>>,
        log: Vec<u8>,
    }
    impl Application for PassApp {
        type Message = Msg;
        fn init(ui: &mut Ui<Msg>) -> Self {
            ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
            let mut form = ui.form().caption("Pass").position(4, 4).size(300, 200);
            let below = form.add(
                Canvas::new()
                    .bounds(20, 20, 200, 160)
                    .color(Color::rgb(0xffffff))
                    .on_mouse(|event| Some(Msg::Below(event))),
            );
            let overlay = form.add(
                Canvas::new()
                    .bounds(0, 0, 300, 200)
                    .mouse_transparent(true)
                    .color(Color::rgb(0x000000)),
            );
            ui[overlay].draw(|d| {
                d.rectangle(
                    Rect::new(10, 10, 20, 20),
                    Color::rgb(0xff0000),
                    Color::rgb(0x00ff00),
                );
            });
            let app = Self {
                below,
                overlay,
                log: Vec::new(),
            };
            let _ = (app.below, app.overlay);
            app
        }
        fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
            self.log.push(match message {
                Msg::Below(event) => {
                    let _ = event.kind;
                    1
                }
            });
        }
    }
    let mut h = Harness::<PassApp>::new(400, 300).expect("GPU");
    let r = h.widget_rect(h.app().below).expect("below rect");
    let before = h.app().log.len();
    h.pointer_move(r.origin() + Point::new(5, 5));
    h.pointer_down();
    h.pointer_up();
    assert!(
        h.app().log.len() > before,
        "the widget beneath receives pointer input through the transparent canvas"
    );
    let overlay_rect = h.widget_rect(h.app().overlay).expect("overlay rect");
    let image = h.render();
    let pixel = image.pixel(overlay_rect.x as u32 + 15, overlay_rect.y as u32 + 15);
    assert_eq!(
        &pixel[..3],
        &[0, 255, 0],
        "the transparent canvas still paints"
    );
}

#[test]
fn canvas_on_tooltip_names_the_pointed_row() {
    use std::time::Duration;
    struct TipApp {
        canvas: Handle<Canvas<()>>,
    }
    impl Application for TipApp {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
            let mut form = ui.form().caption("Tips").position(4, 4).size(240, 180);
            let canvas = form.add(
                Canvas::new()
                    .bounds(10, 10, 160, 80)
                    .color(Color::rgb(0xffffff))
                    .on_tooltip(|point| {
                        let row = point.y / 20;
                        (row == 1).then(|| bevel::Tooltip::new("Second row"))
                    }),
            );
            TipApp { canvas }
        }
        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }
    let mut h = Harness::<TipApp>::new(320, 240).expect("GPU");
    h.ui().set_tooltip_options(
        bevel::TooltipOptions::default()
            .initial(Duration::from_millis(10))
            .reshow(Duration::from_millis(10))
            .autopop(Duration::from_secs(5))
            .max_width(0),
    );
    let rect = h.widget_rect(h.app().canvas).unwrap();
    h.pointer_move(rect.origin() + Point::new(20, 25));
    assert_eq!(h.ui().tooltip_text(), Some("Second row"));
    h.run_timers_after(Duration::from_millis(20));
    assert!(h.ui().has_tooltip());
}
