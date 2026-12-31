//! `Memo::line_numbers`: the gutter follows the vertical scroll, uses the memo's own face
//! and is drawn in every theme. Snapshots are Classic, XP and Vista.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::{
    Application, Font, Handle, Key, Memo, Modifiers, ScrollBars, Theme, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");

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
        let text = (1..=40)
            .map(|line| format!("int value_{line} = {line};"))
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut form = ui
            .form()
            .caption("Memo gutter")
            .position(4, 4)
            .size(320, 240);
        let memo = form.add(
            Memo::new(text)
                .font(mono)
                .font_size(10)
                .line_numbers(true)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .bounds(8, 8, 296, 216)
                .on_scroll(Msg::Scrolled),
        );
        App { memo }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(340, 280).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    h.focus_widget(memo);
    h
}

#[test]
fn the_gutter_scrolls_with_the_memo_in_every_theme() {
    let mut h = harness();
    let memo = h.app().memo;
    h.render();
    assert!(h.ui()[memo].has_line_numbers());
    assert!(h.ui()[memo].gutter_width() > 0);
    assert_eq!(h.ui()[memo].first_visible_line(), 0);
    h.assert_snapshot("memo_gutter");

    h.press_key(Key::PageDown, Modifiers::NONE);
    h.render();
    assert!(
        h.ui()[memo].first_visible_line() > 0,
        "PageDown scrolls the gutter with the text"
    );

    h.ui()
        .set_theme(Theme::try_xp().expect("the XP theme loads"));
    h.render();
    h.assert_snapshot("memo_gutter_xp");
    h.ui()
        .set_theme(Theme::try_vista().expect("the Vista theme loads"));
    h.render();
    h.assert_snapshot("memo_gutter_vista");
}
