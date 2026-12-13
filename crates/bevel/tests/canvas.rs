//! Canvas: GDI-style drawing kept between repaints, and mouse and keyboard input as messages.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Canvas, Color, EdgeStyle, Handle, Image, Key, Modifiers, MouseButton,
    MouseEvent, MouseKind, Point, Rect, Scheme, Ui, testing::Harness,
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
fn a_canvas_without_handlers_lets_clicks_through_to_nothing() {
    let mut h = harness();
    let r = h.widget_rect(h.app().canvas).unwrap();
    h.click(r.origin() + Point::new(5, 5));
    h.mouse_button(MouseButton::Right, true);
    h.mouse_button(MouseButton::Right, false);
    assert!(h.app().log.is_empty());
}
