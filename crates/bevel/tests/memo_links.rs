//! Generic `Memo` links: Ctrl+hover underline and hand cursor, Ctrl+click message and
//! modifier changes from the hovered widget.

#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Arc, Mutex};

use bevel::{
    Application, Color, Font, Handle, Key, Memo, MemoMenuInfo, Modifiers, Point, ScrollBars, Ui,
    testing::{Harness, command_modifiers},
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
    menu_info: Arc<Mutex<Vec<MemoMenuInfo>>>,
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
        let menu_info = Arc::new(Mutex::new(Vec::new()));
        let menu_log = menu_info.clone();
        let memo = form.add(
            Memo::new(TEXT)
                .bounds(8, 8, 384, 184)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .link_at(|offset| link_span(TEXT, offset))
                .on_link_click(Msg::Link)
                .context_menu_items(move |info, _point| {
                    menu_log.lock().expect("menu log").push(info);
                    Vec::new()
                }),
        );
        App {
            memo,
            links: Vec::new(),
            menu_info,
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
    let command = command_modifiers();
    let command_key = if bevel::is_macos() {
        Key::Super
    } else {
        Key::Control
    };
    h.hold(command);
    h.key_down(command_key, command);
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
    h.key_up(command_key, Modifiers::NONE);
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

    h.hold(command);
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

#[test]
fn right_click_places_the_caret_and_keeps_a_selection_under_the_pointer() {
    let text = TEXT;
    let mut h = Harness::<App>::new(440, 240).expect("a GPU adapter");
    let memo = h.app().memo;
    h.focus_widget(memo);
    let _ = h.render();
    let second = text.rfind("link").expect("second link");
    let point = point_on(&mut h, text, "link", 1);
    h.right_click(point);
    let _ = h.render();
    let caret = h.ui()[memo].caret();
    let caret_byte = h.ui()[memo].caret_byte();
    assert!(
        caret >= text[..second].chars().count()
            && caret < text[..second + "link".len()].chars().count(),
        "right-click puts the caret on the clicked character"
    );
    let info = *h
        .app()
        .menu_info
        .lock()
        .expect("menu info")
        .last()
        .expect("menu info");
    assert_eq!(info.byte_index, caret_byte);
    assert_eq!(info.char_index, caret);
    assert!(!info.has_selection);
    h.press_key(Key::Escape, Modifiers::NONE);
    let _ = h.render();

    // A selection under the pointer stays; outside it the click collapses it.
    let start = text[..text.find("and another").expect("selection")]
        .chars()
        .count();
    let end = start + "and another".chars().count();
    h.ui()[memo].set_selection(start, end);
    let inside = point_on(&mut h, text, "another", 0);
    h.right_click(inside);
    let _ = h.render();
    assert_eq!(h.ui()[memo].selection(), (start, end));
    let info = *h
        .app()
        .menu_info
        .lock()
        .expect("menu info")
        .last()
        .expect("menu info");
    assert!(info.has_selection);
    h.press_key(Key::Escape, Modifiers::NONE);
    let _ = h.render();

    let outside = point_on(&mut h, text, "one", 0);
    h.right_click(outside);
    let _ = h.render();
    let (sel_start, sel_end) = h.ui()[memo].selection();
    assert_eq!(
        sel_start, sel_end,
        "clicking outside the selection collapses it"
    );
    let info = *h
        .app()
        .menu_info
        .lock()
        .expect("menu info")
        .last()
        .expect("menu info");
    assert!(!info.has_selection);
    h.press_key(Key::Escape, Modifiers::NONE);
    let _ = h.render();

    // Shift+F10 opens at the caret with the caret's byte offset.
    let caret_index = text[..second].chars().count();
    h.ui()[memo].set_caret(caret_index);
    let _ = h.render();
    h.press_key(Key::F(10), Modifiers::SHIFT);
    let _ = h.render();
    let info = *h
        .app()
        .menu_info
        .lock()
        .expect("menu info")
        .last()
        .expect("menu info");
    assert_eq!(info.byte_index, second);
    h.press_key(Key::Escape, Modifiers::NONE);
}
