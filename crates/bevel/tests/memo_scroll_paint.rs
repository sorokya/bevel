//! The memo's gutter, mark margin and text must be painted from the same scroll position in
//! the frame after a key scrolls the caret, not one frame later.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Font, Handle, Image, Key, MarkId, Memo, Modifiers, ScrollBars, Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");
const MARK: MarkId = MarkId::new(1);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Scrolled,
}

struct App {
    memo: Handle<Memo<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mono = Font::from_bytes(MONO).expect("valid mono font");
        // Long lines wrap: the gutter and mark margin shrink the text width, so the first
        // paint lays the text out differently from the margins the key handler saw.
        let text = (1..=40)
            .map(|line| {
                format!(
                    "int value_{line} = some_function_with_a_long_name({line}, {line}); // trailing comment"
                )
            })
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut form = ui
            .form()
            .caption("Memo scroll paint")
            .position(4, 4)
            .size(320, 240);
        let memo = form.add(
            Memo::new(text)
                .font(mono)
                .font_size(10)
                .mark_margin(24)
                .line_numbers(true)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Both)
                .bounds(8, 8, 296, 216)
                .on_scroll(Msg::Scrolled),
        );
        let mut app = App { memo };
        app.register_mark(ui);
        app
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

impl App {
    fn register_mark(&mut self, ui: &mut Ui<Msg>) {
        let mut rgba = vec![0u8; 13 * 13 * 4];
        for pixel in rgba.as_chunks_mut::<4>().0 {
            *pixel = [0xc0, 0x00, 0x00, 0xff];
        }
        let dot = Image::from_rgba(13, 13, rgba).expect("a 13×13 mark");
        let memo = &mut ui[self.memo];
        memo.set_mark_image(MARK, Some(dot));
        memo.set_line_mark(10, Some(MARK));
    }
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(340, 280).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    h.focus_widget(memo);
    h
}

/// Renders exactly one frame after the last key, then a second frame with no changes at all;
/// the two pictures must be identical.
fn assert_one_frame_matches_the_next(h: &mut Harness<App>, what: &str) {
    let first = h.render();
    let second = h.render();
    assert!(
        first == second,
        "{what}: the frame after the key painted the gutter and marks at a stale scroll"
    );
}

#[test]
fn down_past_the_last_visible_line_paints_one_frame() {
    let mut h = harness();
    let memo = h.app().memo;
    for _ in 0..20 {
        h.press_key(Key::Down, Modifiers::NONE);
    }
    assert!(h.ui()[memo].first_visible_line() > 0);
    assert_one_frame_matches_the_next(&mut h, "Down past the last visible line");
}

#[test]
fn page_down_paints_one_frame() {
    let mut h = harness();
    let memo = h.app().memo;
    h.press_key(Key::PageDown, Modifiers::NONE);
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert!(h.ui()[memo].first_visible_line() > 0);
    assert_one_frame_matches_the_next(&mut h, "PageDown");
}

#[test]
fn ctrl_end_paints_one_frame() {
    let mut h = harness();
    let memo = h.app().memo;
    h.press_key(Key::End, command_modifiers());
    assert!(h.ui()[memo].first_visible_line() > 0);
    assert_one_frame_matches_the_next(&mut h, "Ctrl+End");
}

#[test]
fn enter_on_the_last_line_paints_one_frame() {
    let mut h = harness();
    let memo = h.app().memo;
    h.press_key(Key::End, command_modifiers());
    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(h.ui()[memo].lines().count() > 40);
    assert!(h.ui()[memo].first_visible_line() > 0);
    assert_one_frame_matches_the_next(&mut h, "Enter on the last line");
}

#[test]
fn up_past_the_first_line_paints_one_frame() {
    let mut h = harness();
    let memo = h.app().memo;
    h.press_key(Key::End, command_modifiers());
    h.press_key(Key::Home, Modifiers::NONE);
    let bottom = h.ui()[memo].first_visible_line();
    let mut top = bottom;
    for _ in 0..200 {
        h.press_key(Key::Up, Modifiers::NONE);
        top = h.ui()[memo].first_visible_line();
        if top < bottom && top > 0 {
            break;
        }
    }
    assert!(
        top > 0 && top < bottom,
        "Up left the view part-way down: top={top} bottom={bottom}"
    );
    assert_one_frame_matches_the_next(&mut h, "Up past the first line");
}
