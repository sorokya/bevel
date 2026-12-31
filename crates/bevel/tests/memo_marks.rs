//! `Memo`'s generic gutter marks and line highlights: the pieces a debugger editor builds
//! breakpoints and its execution point from. Snapshots are Classic, XP and Vista.
//!
//! The mark pictures here are original primitives (a filled dot, a hollow dot and an arrow),
//! not copies of any IDE's art.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use std::time::Duration;

use bevel::{
    Application, Color, Font, Handle, Image, Key, MarkId, Memo, Menu, MenuItem, Modifiers, Point,
    ScrollBars, Shortcut, Theme, TooltipOptions, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");

const BREAK: MarkId = MarkId::new(1);
const EXEC: MarkId = MarkId::new(2);
const DISABLED: MarkId = MarkId::new(3);

const BREAK_BG: Color = Color::rgb(0xa0_00_00);
const BREAK_DOT: Color = Color::rgb(0xc0_00_00);
const EXEC_BG: Color = Color::rgb(0x00_00_80);
const EXEC_ARROW: Color = Color::rgb(0x00_a0_00);

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Gutter(usize),
    ToggleCaret,
}

struct App {
    memo: Handle<Memo<Msg>>,
}

impl App {
    fn toggle(&mut self, ui: &mut Ui<Msg>, line: usize) {
        let memo = &mut ui[self.memo];
        if memo.line_mark(line) == Some(BREAK) {
            memo.set_line_mark(line, None);
            memo.set_line_highlight(line, None);
        } else {
            memo.set_line_mark(line, Some(BREAK));
            memo.set_line_highlight(line, Some((BREAK_BG, Color::rgb(0xffffff))));
        }
    }
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mono = Font::from_bytes(MONO).expect("valid mono font");
        let text = (0..14)
            .map(|line| format!("int value_{line} = {line};"))
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut form = ui
            .form()
            .caption("Memo marks")
            .position(4, 4)
            .size(340, 260)
            .menu(
                Menu::new().submenu(
                    "&Run",
                    Menu::new()
                        .item(
                            MenuItem::new("Toggle &Breakpoint")
                                .with_shortcut(Shortcut::key(Key::F(5)))
                                .on_click(Msg::ToggleCaret),
                        )
                        .item(MenuItem::new("&Reset")),
                ),
            );
        let memo = form.add(
            Memo::new(text)
                .font(mono)
                .font_size(10)
                .mark_margin(24)
                .line_numbers(true)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .bounds(8, 8, 316, 216)
                .on_gutter_click(Msg::Gutter)
                .hover_hint(|text, index| {
                    let start = text[..text
                        .char_indices()
                        .nth(index)
                        .map_or(text.len(), |(byte, _)| byte)]
                        .rfind(|c: char| !c.is_alphanumeric() && c != '_')
                        .map_or(0, |byte| byte + 1);
                    let rest = &text[start..];
                    let end = rest
                        .find(|c: char| !c.is_alphanumeric() && c != '_')
                        .unwrap_or(rest.len());
                    let word = &rest[..end];
                    word.starts_with("value")
                        .then(|| "value_7 = 7 (hover)".to_owned())
                }),
        );
        let mut app = App { memo };
        app.register_marks(ui);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Gutter(line) => self.toggle(ui, line),
            Msg::ToggleCaret => {
                let caret = ui[self.memo].caret();
                let text = ui[self.memo].text().to_owned();
                let prefix: String = text.chars().take(caret).collect();
                let line = prefix.matches('\n').count();
                self.toggle(ui, line);
            }
        }
    }
}

impl App {
    fn register_marks(&mut self, ui: &mut Ui<Msg>) {
        let memo = &mut ui[self.memo];
        memo.set_mark_image(BREAK, Some(dot(Color::rgb(0xc0_00_00), true)));
        memo.set_mark_image(EXEC, Some(arrow()));
        memo.set_mark_image(DISABLED, Some(dot(Color::rgb(0x80_00_00), false)));
    }
}

/// A 13×13 round mark with a 1 px dark edge; `filled` false leaves the middle hollow.
fn dot(color: Color, filled: bool) -> Image {
    const SIZE: u32 = 13;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let edge = Color::rgb(0x40_00_00);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 6;
            let dy = y as i32 - 6;
            let d2 = dx * dx + dy * dy;
            let pixel = if d2 <= 30 {
                if filled || d2 >= 16 {
                    Some(color)
                } else {
                    None
                }
            } else if d2 <= 36 {
                Some(edge)
            } else {
                None
            };
            if let Some(pixel) = pixel {
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i] = pixel.r;
                rgba[i + 1] = pixel.g;
                rgba[i + 2] = pixel.b;
                rgba[i + 3] = 0xff;
            }
        }
    }
    Image::from_rgba(SIZE, SIZE, rgba).expect("a 9×9 RGBA image")
}

/// A 9×9 right-pointing execution arrow in the yellow IDE color.
fn arrow() -> Image {
    const SIZE: u32 = 9;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let body = EXEC_ARROW;
    let edge = Color::rgb(0x00_50_00);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 2;
            let dy = (y as i32 - 6).abs();
            if dx >= dy && dx <= 8 {
                let color = if dx == dy || dx == 8 { edge } else { body };
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i] = color.r;
                rgba[i + 1] = color.g;
                rgba[i + 2] = color.b;
                rgba[i + 3] = 0xff;
            }
        }
    }
    Image::from_rgba(SIZE, SIZE, rgba).expect("a 9×9 RGBA image")
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(360, 300).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    h.focus_widget(memo);
    h
}

/// The first character index of `line`.
fn line_start(text: &str, line: usize) -> usize {
    text.split('\n')
        .take(line)
        .map(|source| source.chars().count() + 1)
        .sum()
}

/// The window point in the middle of `line`'s text row, `dx` pixels in.
fn line_point(h: &mut Harness<App>, line: usize, dx: i32) -> Point {
    let memo = h.app().memo;
    let text = h.ui()[memo].text().to_owned();
    let index = line_start(&text, line);
    let caret = h.ui()[memo]
        .caret_rect_at(index)
        .expect("the line is in the text");
    let widget = h.widget_rect(memo).expect("the memo is shown");
    Point::new(
        widget.x + caret.x + dx,
        widget.y + caret.y + caret.height / 2,
    )
}

fn pixel(h: &mut Harness<App>, point: Point) -> [u8; 4] {
    h.render()
        .pixel(point.x.max(0) as u32, point.y.max(0) as u32)
}

/// The center of `line`'s mark slot in the mark margin.
fn mark_center(h: &mut Harness<App>, line: usize) -> Point {
    h.render();
    let memo = h.app().memo;
    let text = h.ui()[memo].text().to_owned();
    let caret = h.ui()[memo]
        .caret_rect_at(line_start(&text, line))
        .expect("the line is in the text");
    let widget = h.widget_rect(memo).expect("the memo is shown");
    let margin = h.ui()[memo].mark_margin_width();
    assert!(margin >= 20, "the mark margin has its own width");
    Point::new(
        widget.x + 2 + margin / 2,
        widget.y + caret.y + caret.height / 2,
    )
}

#[test]
fn f5_and_a_gutter_click_toggle_a_mark_and_its_line_colour() {
    let mut h = harness();
    h.render();
    let memo = h.app().memo;
    assert_eq!(h.ui()[memo].line_mark(0), None);

    h.press_key(Key::F(5), Modifiers::NONE);
    h.render();
    assert_eq!(h.ui()[memo].line_mark(0), Some(BREAK));
    assert_eq!(
        h.ui()[memo].line_highlight(0).map(|(bg, _)| bg),
        Some(BREAK_BG)
    );
    // Inside the text row, not the gutter: the whole line is red.
    let point = line_point(&mut h, 0, 5);
    let [r, g, b, _] = pixel(&mut h, point);
    assert_eq!((r, g, b), (BREAK_BG.r, BREAK_BG.g, BREAK_BG.b));

    // The dot is centered in its own margin, separate from the line-number digits.
    let center = mark_center(&mut h, 0);
    let [r, g, b, _] = pixel(&mut h, center);
    assert_eq!((r, g, b), (BREAK_DOT.r, BREAK_DOT.g, BREAK_DOT.b));
    let memo = h.app().memo;
    assert!(h.ui()[memo].mark_margin_width() > 0);
    assert!(h.ui()[memo].gutter_width() > 0);

    // Clicking the mark margin of line 2 toggles that line instead of moving the caret.
    let caret = h.ui()[memo].caret();
    let widget = h.widget_rect(memo).expect("the memo is shown");
    let height = h.ui()[memo].line_height();
    let margin = h.ui()[memo].mark_margin_width();
    let point = Point::new(
        widget.x + 2 + margin / 2,
        widget.y + 2 + 2 * height + height / 2,
    );
    h.click(point);
    h.render();
    assert_eq!(h.ui()[memo].line_mark(2), Some(BREAK));
    assert_eq!(
        h.ui()[memo].caret(),
        caret,
        "a gutter click keeps the caret"
    );
    let point = line_point(&mut h, 2, 5);
    let [r, g, b, _] = pixel(&mut h, point);
    assert_eq!((r, g, b), (BREAK_BG.r, BREAK_BG.g, BREAK_BG.b));

    // A second F5 on the caret's line clears only that line's mark and highlight.
    h.press_key(Key::F(5), Modifiers::NONE);
    h.render();
    assert_eq!(h.ui()[memo].line_mark(0), None);
    assert_eq!(h.ui()[memo].line_highlight(0), None);
    assert_eq!(h.ui()[memo].line_mark(2), Some(BREAK));
}

#[test]
fn a_hover_hint_shows_the_word_under_the_pointer() {
    let mut h = harness();
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(Duration::ZERO)
            .reshow(Duration::ZERO)
            .autopop(Duration::ZERO)
            .max_width(0),
    );
    h.render();
    let point = line_point(&mut h, 3, 30);
    h.pointer_move(point);
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(
        h.ui().tooltip_text(),
        Some("value_7 = 7 (hover)"),
        "the word under the pointer supplies the hint"
    );
}

#[test]
fn a_breakpoint_dot_and_the_execution_arrow_share_a_line() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_line_mark(2, Some(BREAK));
    h.ui()[memo].add_line_mark(2, EXEC);
    h.ui()[memo].set_line_highlight(2, Some((EXEC_BG, Color::rgb(0xffffff))));
    assert_eq!(h.ui()[memo].line_marks(2), &[BREAK, EXEC]);
    h.render();

    // The arrow is painted over the dot, while the dot's fill still rings it.
    let center = mark_center(&mut h, 2);
    let [r, g, b, _] = pixel(&mut h, center);
    assert_eq!((r, g, b), (EXEC_ARROW.r, EXEC_ARROW.g, EXEC_ARROW.b));
    let rim = Point::new(center.x, center.y - 5);
    let [r, g, b, _] = pixel(&mut h, rim);
    assert_eq!(
        (r, g, b),
        (BREAK_DOT.r, BREAK_DOT.g, BREAK_DOT.b),
        "the breakpoint's fill is still visible around the arrow"
    );

    // The execution color wins the row over the breakpoint color.
    let point = line_point(&mut h, 2, 5);
    let [r, g, b, _] = pixel(&mut h, point);
    assert_eq!((r, g, b), (EXEC_BG.r, EXEC_BG.g, EXEC_BG.b));
}

#[test]
fn marks_and_highlights_are_drawn_in_each_theme() {
    let mut h = harness();
    let memo = h.app().memo;
    let marks = [(2, BREAK), (5, EXEC), (8, DISABLED), (11, BREAK)];
    for (line, mark) in marks {
        h.ui()[memo].set_line_mark(line, Some(mark));
    }
    h.ui()[memo].add_line_mark(2, EXEC);
    h.ui()[memo].set_line_highlight(2, Some((EXEC_BG, Color::rgb(0xffffff))));
    h.ui()[memo].set_line_highlight(5, Some((EXEC_BG, Color::rgb(0xffffff))));
    h.ui()[memo].set_line_highlight(11, Some((BREAK_BG, Color::rgb(0xffffff))));
    h.render();
    h.assert_snapshot("memo_marks");

    h.ui()
        .set_theme(Theme::try_xp().expect("the XP theme loads"));
    h.render();
    h.assert_snapshot("memo_marks_xp");
    h.ui()
        .set_theme(Theme::try_vista().expect("the Vista theme loads"));
    h.render();
    h.assert_snapshot("memo_marks_vista");
}
