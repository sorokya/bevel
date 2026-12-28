//! Generic `Memo` links: Ctrl+hover underline and hand cursor, Ctrl+click message and
//! modifier changes from the hovered widget.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Color, Font, Handle, Key, Memo, Modifiers, Point, ScrollBars, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const TEXT: &str = "one link and another link";

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Link(usize),
}

struct App {
    memo: Handle<Memo<Msg>>,
    links: Vec<usize>,
}

fn link_span(text: &str, offset: usize) -> Option<(usize, usize)> {
    let needle = "link";
    let mut from = 0;
    while let Some(index) = text[from..].find(needle) {
        let start = from + index;
        let end = start + needle.len();
        if start <= offset && offset < end {
            return Some((start, end));
        }
        from = end;
    }
    None
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Memo links")
            .position(0, 0)
            .size(400, 200);
        let memo = form.add(
            Memo::new(TEXT)
                .bounds(8, 8, 384, 184)
                .word_wrap(false)
                .scroll_bars(ScrollBars::Both)
                .link_at(|offset| link_span(TEXT, offset))
                .on_link_click(Msg::Link),
        );
        App {
            memo,
            links: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Link(offset) => self.links.push(offset),
        }
    }
}

fn point_on(h: &mut Harness<App>, text: &str, needle: &str, occurrence: usize) -> Point {
    let memo = h.app().memo;
    let byte = text
        .match_indices(needle)
        .nth(occurrence)
        .expect("occurrence")
        .0;
    let start = text[..byte].chars().count();
    let end = start + needle.chars().count();
    let widget = h.widget_rect(memo).expect("memo");
    let a = h.ui()[memo].caret_rect_at(start).expect("start");
    let b = h.ui()[memo].caret_rect_at(end).expect("end");
    Point::new(widget.x + (a.x + b.x) / 2, widget.y + a.y + a.height / 2)
}

#[test]
fn ctrl_hover_underlines_links_and_ctrl_click_reports_the_byte_offset() {
    let text = TEXT;
    let mut h = Harness::<App>::new(440, 240).expect("a GPU adapter");
    let memo = h.app().memo;
    h.focus_widget(memo);
    let _ = h.render();
    let point = point_on(&mut h, text, "link", 0);
    let widget = h.widget_rect(memo).expect("memo");
    let start_byte = text.find("link").expect("link");
    let start_char = text[..start_byte].chars().count();
    let end_char = start_char + "link".len();

    h.pointer_move(point);
    let _ = h.render();
    assert_ne!(h.cursor(), bevel::Cursor::Hand, "plain hover is not a link");
    h.hold(Modifiers::CTRL);
    h.key_down(Key::Control, Modifiers::CTRL);
    h.pointer_move(point);
    let _ = h.render();
    assert_eq!(h.cursor(), bevel::Cursor::Hand, "Ctrl+hover shows a hand");
    let a = h.ui()[memo].caret_rect_at(start_char).expect("start");
    let b = h.ui()[memo].caret_rect_at(end_char).expect("end");
    let blue = Color::rgb(0x00_00_ff);
    let image = h.render();
    let pixel = image.pixel(
        (widget.x + (a.x + b.x) / 2) as u32,
        (widget.y + a.y + a.height - 2) as u32,
    );
    assert_eq!(
        (pixel[0], pixel[1], pixel[2]),
        (blue.r, blue.g, blue.b),
        "Ctrl+hover underlines the link in the link colour"
    );

    h.hold(Modifiers::NONE);
    h.key_up(Key::Control, Modifiers::NONE);
    let _ = h.render();
    assert_ne!(
        h.cursor(),
        bevel::Cursor::Hand,
        "Ctrl release drops the hand"
    );
    let image = h.render();
    let pixel = image.pixel(
        (widget.x + (a.x + b.x) / 2) as u32,
        (widget.y + a.y + a.height - 2) as u32,
    );
    assert_ne!(
        (pixel[0], pixel[1], pixel[2]),
        (blue.r, blue.g, blue.b),
        "Ctrl release removes the underline"
    );

    h.hold(Modifiers::CTRL);
    h.pointer_move(point);
    h.pointer_leave();
    let _ = h.render();
    assert_ne!(h.cursor(), bevel::Cursor::Hand, "leaving drops the hand");

    let point = point_on(&mut h, text, "link", 1);
    h.pointer_move(point);
    h.click(point);
    let _ = h.render();
    let second = text.rfind("link").expect("second link");
    assert_eq!(h.app().links.len(), 1, "one Ctrl+click message");
    assert!(
        h.app().links[0] >= second && h.app().links[0] < second + "link".len(),
        "Ctrl+click sends the clicked byte offset inside the link: {:?}",
        h.app().links
    );
}
