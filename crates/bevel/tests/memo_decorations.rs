//! `Memo`'s compiler-style decorations: the 2002 IDEs' red and green squiggles, straight
//! underlines and boxes. Pixels, hover hints and the shift through edits are checked here;
//! the snapshots are Classic, XP and Vista.
//!
//! The squiggle geometry is measured from archived Visual Studio .NET 2002 and C++Builder 5
//! screen captures: one pixel thick, a two-pixel period, in the two rows under the glyph
//! baseline. The pixels here are drawn from primitives, never copied from those captures.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use std::time::Duration;

use bevel::{
    Application, Color, Decoration, DecorationStyle, Font, Handle, Key, Memo, Modifiers,
    ScrollBars, Theme, TooltipOptions, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf");

const ERROR: Color = Color::rgb(0xc0_00_00);
const WARNING: Color = Color::rgb(0x00_80_00);
const LINK: Color = Color::rgb(0x00_00_c0);

#[derive(Debug, Clone, PartialEq)]
enum Msg {}

struct App {
    memo: Handle<Memo<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mono = Font::from_bytes(MONO).expect("valid mono font");
        let text = (0..8)
            .map(|line| format!("int value_{line} = {line};"))
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut form = ui
            .form()
            .caption("Memo decorations")
            .position(4, 4)
            .size(340, 260);
        let memo = form.add(
            Memo::new(text)
                .font(mono)
                .font_size(10)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .bounds(8, 8, 316, 216),
        );
        App { memo }
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(360, 300).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    h.focus_widget(memo);
    h
}

fn sample_decorations() -> Vec<Decoration> {
    vec![
        Decoration::new((0, 4, 11), DecorationStyle::Squiggle(ERROR))
            .hint("E2451 Undefined symbol 'value_0'"),
        Decoration::new((1, 4, 11), DecorationStyle::Squiggle(WARNING))
            .hint("W8004 'value_1' is never used"),
        Decoration::new((2, 0, 3), DecorationStyle::Underline(LINK)),
        Decoration::new((3, 0, 9), DecorationStyle::Box(LINK)),
    ]
}

/// The first character index of `line`.
fn line_start(text: &str, line: usize) -> usize {
    text.split('\n')
        .take(line)
        .map(|source| source.chars().count() + 1)
        .sum()
}

/// The widget-relative caret rectangle at the start of `line`.
fn row(h: &mut Harness<App>, line: usize) -> bevel::Rect {
    let memo = h.app().memo;
    let text = h.ui()[memo].text().to_owned();
    h.ui()[memo]
        .caret_rect_at(line_start(&text, line))
        .expect("the line is laid out")
}

fn pixel(h: &mut Harness<App>, x: i32, y: i32) -> [u8; 4] {
    let memo = h.app().memo;
    let widget = h.widget_rect(memo).expect("the memo is shown");
    h.render()
        .pixel((widget.x + x).max(0) as u32, (widget.y + y).max(0) as u32)
}

#[test]
fn squiggles_underlines_and_boxes_use_the_measured_rows() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_decorations(sample_decorations());
    h.render();
    let height = h.ui()[memo].line_height();
    let first = row(&mut h, 0);
    let color = ERROR;
    let bottom = first.y + height - 2;
    // The squiggle alternates its two rows every pixel: a one-pixel zigzag, 2 px period.
    for x in 0..28 {
        let y = bottom + (x & 1);
        let [r, g, b, _] = pixel(&mut h, first.x + 4 * 8 + x, y);
        assert_eq!(
            (r, g, b),
            (color.r, color.g, color.b),
            "squiggle pixel at x {x}"
        );
        let other = bottom + (1 - (x & 1));
        let [r, g, b, _] = pixel(&mut h, first.x + 4 * 8 + x, other);
        assert_ne!(
            (r, g, b),
            (color.r, color.g, color.b),
            "the zigzag has one pixel per column at x {x}"
        );
    }

    // An underline is one straight row at the same baseline, in its own color.
    let second = row(&mut h, 2);
    let bottom = second.y + height - 2;
    for x in 0..24 {
        let [r, g, b, _] = pixel(&mut h, second.x + x, bottom);
        assert_eq!((r, g, b), (LINK.r, LINK.g, LINK.b), "underline at x {x}");
    }

    // A box has a top row two pixels under the cell's top, a bottom row at the squiggle's
    // baseline, and one-pixel sides.
    let third = row(&mut h, 3);
    let top = third.y + 1;
    let bottom = third.y + height - 2;
    for x in 0..72 {
        let [r, g, b, _] = pixel(&mut h, third.x + x, top);
        assert_eq!((r, g, b), (LINK.r, LINK.g, LINK.b), "box top at x {x}");
        let [r, g, b, _] = pixel(&mut h, third.x + x, bottom);
        assert_eq!((r, g, b), (LINK.r, LINK.g, LINK.b), "box bottom at x {x}");
    }
    for y in top..=bottom {
        let [r, g, b, _] = pixel(&mut h, third.x, y);
        assert_eq!((r, g, b), (LINK.r, LINK.g, LINK.b), "box left at y {y}");
    }
}

#[test]
fn decorations_shift_through_typing_and_dropping_the_marked_text() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_decorations(vec![Decoration::new(
        (0, 4, 11),
        DecorationStyle::Squiggle(ERROR),
    )]);
    h.ui()[memo].set_caret(0);
    h.type_text("X");
    assert_eq!(h.ui()[memo].decorations()[0].range, (0, 5, 12));

    // Typing inside the marked word extends it.
    h.ui()[memo].set_caret(7);
    h.type_text("-");
    assert_eq!(h.ui()[memo].decorations()[0].range, (0, 5, 13));

    // A newline before the line moves the decoration down with its text.
    h.ui()[memo].set_caret(0);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].decorations()[0].range, (1, 5, 13));

    // Deleting the marked word drops the decoration.
    let start = line_start(h.ui()[memo].text(), 1);
    h.ui()[memo].set_selection(start + 5, start + 13);
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert!(h.ui()[memo].decorations().is_empty());
}

#[test]
fn hovering_a_decorated_range_shows_its_hint() {
    let mut h = harness();
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(Duration::ZERO)
            .reshow(Duration::ZERO)
            .autopop(Duration::ZERO)
            .max_width(0),
    );
    let memo = h.app().memo;
    h.ui()[memo].set_decorations(sample_decorations());
    h.render();
    let row = row(&mut h, 0);
    let widget = h.widget_rect(memo).expect("the memo is shown");
    h.pointer_move(bevel::Point::new(
        widget.x + row.x + 4 * 8 + 4,
        widget.y + row.y + 4,
    ));
    h.run_timers_after(Duration::from_millis(1));
    assert_eq!(
        h.ui().tooltip_text(),
        Some("E2451 Undefined symbol 'value_0'")
    );
}

#[test]
fn decorations_are_drawn_in_each_theme() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_decorations(sample_decorations());
    h.render();
    h.assert_snapshot("memo_decorations");

    h.ui()
        .set_theme(Theme::try_xp().expect("the XP theme loads"));
    h.render();
    h.assert_snapshot("memo_decorations_xp");
    h.ui()
        .set_theme(Theme::try_vista().expect("the Vista theme loads"));
    h.render();
    h.assert_snapshot("memo_decorations_vista");
}
