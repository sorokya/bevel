//! `Memo` toolkit features used by the quest editor: live chip clicks/hover, auto-indent,
//! brace pairs, block indent, comment toggle and snippet completion templates.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Chip, ChipEvent, Color, CompletionContext, CompletionItem, CompletionKind,
    CompletionStyle, Font, Handle, Key, Memo, Modifiers, Point, ScrollBars, Signature,
    SignatureContext, Tooltip, TooltipOptions, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(String),
    Chip(ChipEvent),
    Accepted(String),
}

struct App {
    memo: Handle<Memo<Msg>>,
    events: Vec<Msg>,
}

fn completions(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    if context.text.starts_with("Show") {
        return vec![
            CompletionItem::new("ShowHint", CompletionKind::Method)
                .insert("ShowHint(${1:first text}, ${2:second})")
                .detail("ShowHint(text: string)"),
        ];
    }
    if context.text.starts_with("@") {
        return Vec::new();
    }
    vec![
        CompletionItem::new("Potion of Terror", CompletionKind::Field)
            .match_text("Potion of Terror"),
        CompletionItem::new("wooden_sword", CompletionKind::Field).match_text("wooden_sword"),
    ]
}

fn signatures(context: &SignatureContext<'_>) -> Vec<Signature> {
    if context.name == "ShowHint" {
        vec![
            Signature::new("ShowHint")
                .parameter("text: string")
                .doc("Show a hint."),
        ]
    } else {
        Vec::new()
    }
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Memo quest")
            .position(0, 0)
            .size(480, 320);
        let memo = form.add(
            Memo::new("")
                .bounds(8, 8, 464, 304)
                .word_wrap(false)
                .scroll_bars(ScrollBars::Both)
                .want_tab(true)
                .auto_indent(true)
                .auto_close_braces(true)
                .line_comment("// ")
                .completion_style(CompletionStyle::IntelliSense)
                .completion_source(completions)
                .signature_source(signatures)
                .on_chip_click(Msg::Chip)
                .on_change(Msg::Changed)
                .on_completion(Msg::Accepted),
        );
        App {
            memo,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.events.push(message);
    }
}

fn harness(text: &str) -> Harness<App> {
    let mut h = Harness::<App>::new(520, 360).expect("a GPU adapter");
    let memo = h.app().memo;
    h.ui()[memo].set_text(text);
    h.focus_widget(memo);
    h
}

fn caret_point(h: &mut Harness<App>, index: usize) -> Point {
    let memo = h.app().memo;
    let widget = h.widget_rect(memo).expect("memo shown");
    let caret = h.ui()[memo].caret_rect_at(index).expect("caret rect");
    Point::new(widget.x + caret.x, widget.y + caret.y + caret.height / 2)
}

#[test]
fn chip_clicks_hover_arrow_and_tooltip() {
    let mut h = harness("state Begin { }");
    let memo = h.app().memo;
    h.ui()[memo].set_chips(vec![
        Chip::new((0, 6, 11), Color::rgb(0xe0_e8_ff)).label("Begin", Color::rgb(0x00_00_00)),
    ]);
    h.ui()[memo].set_chip_tooltip(Some(|index| {
        (index == 0).then(|| Tooltip::new("Start state\nLine 1"))
    }));
    h.render();
    let start = caret_point(&mut h, 6);
    let end = caret_point(&mut h, 11);
    let center = Point::new((start.x + end.x) / 2, start.y);
    let arrow = Point::new(end.x - 3, start.y);

    // Hover shows the record card, not the widget hint, and the arrow area has a hand cursor.
    h.ui().set_tooltip_options(TooltipOptions {
        initial: std::time::Duration::ZERO,
        reshow: std::time::Duration::ZERO,
        autopop: std::time::Duration::ZERO,
        max_width: 0,
    });
    h.pointer_move(center);
    h.fire_due_timers();
    let tooltip = h.ui().tooltip_text().unwrap_or("").to_owned();
    assert!(tooltip.contains("Start state"), "chip tooltip: {tooltip}");
    let widget = h.widget_rect(memo).unwrap();
    let center_local = Point::new(center.x - widget.x, center.y - widget.y);
    let hit = h.ui()[memo].chip_at_point(center_local).expect("chip hit");
    assert_eq!(hit.index, 0);
    assert!(!hit.arrow);
    h.pointer_move(arrow);
    let widget = h.widget_rect(memo).unwrap();
    let arrow_local = Point::new(arrow.x - widget.x, arrow.y - widget.y);
    let hit = h.ui()[memo].chip_at_point(arrow_local).expect("arrow hit");
    assert!(hit.arrow, "the right edge is the drop-down arrow");
    assert_eq!(h.cursor(), bevel::Cursor::Hand);
    h.pointer_move(Point::new(2, 2));

    // A single click places the caret; a double click opens the picker event.
    let baseline = h.app().events.len();
    h.click(center);
    let after_single: Vec<ChipEvent> = h.app().events[baseline..]
        .iter()
        .filter_map(|m| match m {
            Msg::Chip(event) => Some(*event),
            _ => None,
        })
        .collect();
    assert!(
        after_single.is_empty(),
        "a single click does not open the picker"
    );
    let baseline = h.app().events.len();
    h.double_click(center);
    let events: Vec<ChipEvent> = h.app().events[baseline..]
        .iter()
        .filter_map(|m| match m {
            Msg::Chip(event) => Some(*event),
            _ => None,
        })
        .collect();
    assert!(
        events.iter().any(|event| event.clicks >= 2 && !event.arrow),
        "double click emits a chip event: {events:?}"
    );

    // The arrow click and Ctrl+click emit single-click events with their flag.
    let baseline = h.app().events.len();
    h.click(arrow);
    let arrow_events: Vec<ChipEvent> = h.app().events[baseline..]
        .iter()
        .filter_map(|m| match m {
            Msg::Chip(event) => Some(*event),
            _ => None,
        })
        .collect();
    assert!(
        arrow_events.iter().any(|event| event.arrow),
        "arrow click event: {arrow_events:?}"
    );
    let baseline = h.app().events.len();
    h.hold(Modifiers::CTRL);
    h.click(center);
    h.hold(Modifiers::NONE);
    let ctrl_events: Vec<ChipEvent> = h.app().events[baseline..]
        .iter()
        .filter_map(|m| match m {
            Msg::Chip(event) => Some(*event),
            _ => None,
        })
        .collect();
    assert!(
        ctrl_events
            .iter()
            .any(|event| event.ctrl && event.clicks == 1),
        "Ctrl+click event: {ctrl_events:?}"
    );
}

#[test]
fn indent_braces_comments_and_undo_helpers() {
    // Braces close themselves and keep the caret between them.
    let mut h = harness("");
    let memo = h.app().memo;
    h.type_text("{");
    assert_eq!(h.ui()[memo].text(), "{}");
    assert_eq!(h.ui()[memo].caret(), 1);
    h.type_text("x");
    assert_eq!(h.ui()[memo].text(), "{x}");
    // Typing `{` before an existing `}` does not duplicate it.
    h.ui()[memo].set_text("}");
    h.ui()[memo].set_caret(0);
    h.type_text("{");
    assert_eq!(h.ui()[memo].text(), "{}");

    // Enter keeps the line's indent and adds one level after `{`.
    h.ui()[memo].set_text("state Begin\n{");
    let end = h.ui()[memo].text().chars().count();
    h.ui()[memo].set_caret(end);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "state Begin\n{\n\t");
    // Enter between `{` and `}` splits the pair onto separate lines.
    h.ui()[memo].set_text("{\n}");
    h.ui()[memo].set_caret(1);
    h.type_text("{");
    h.ui()[memo].set_text("{}");
    h.ui()[memo].set_caret(1);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "{\n\t\n}");

    // Tab and Shift+Tab indent and outdent selected lines.
    h.ui()[memo].set_text("one\ntwo");
    h.ui()[memo].select(0, 7);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "\tone\n\ttwo");
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(h.ui()[memo].text(), "one\ntwo");

    // Ctrl+/ comments and uncomments the selected lines.
    h.ui()[memo].set_text("one\ntwo");
    h.ui()[memo].select(0, 7);
    h.press_key(Key::Char('/'), Modifiers::CTRL);
    assert_eq!(h.ui()[memo].text(), "// one\n// two");
    h.press_key(Key::Char('/'), Modifiers::CTRL);
    assert_eq!(h.ui()[memo].text(), "one\ntwo");
}

#[test]
fn completion_matches_words_and_templates_tab_through_fields() {
    // Records match any word of their display name or key.
    let mut h = harness("some text");
    let memo = h.app().memo;
    h.ui()[memo].set_text("Terr");
    h.ui()[memo].set_caret(4);
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert!(h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].completion_selected(), Some("Potion of Terror"));
    h.press_key(Key::Escape, Modifiers::NONE);
    h.ui()[memo].set_text("sword");
    h.ui()[memo].set_caret(5);
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert_eq!(h.ui()[memo].completion_selected(), Some("wooden_sword"));
    h.press_key(Key::Escape, Modifiers::NONE);

    // A call template inserts its whole call and lets Tab move through its fields.
    h.ui()[memo].set_text("Show");
    h.ui()[memo].set_caret(4);
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert!(h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].completion_selected(), Some("ShowHint"));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "ShowHint(first text, second)");
    let (start, end) = h.ui()[memo].selection();
    assert_eq!(&h.ui()[memo].text()[start..end], "first text");
    assert!(
        h.ui()[memo].hint_open(),
        "the call hint opens on the template"
    );
    assert_eq!(h.ui()[memo].hint_argument(), Some(0));
    h.press_key(Key::Tab, Modifiers::NONE);
    let (start, end) = h.ui()[memo].selection();
    assert_eq!(&h.ui()[memo].text()[start..end], "second");
    assert_eq!(h.ui()[memo].hint_argument(), Some(1));
    h.type_text("other");
    assert_eq!(h.ui()[memo].text(), "ShowHint(first text, other)");
    assert_eq!(
        h.ui()[memo].caret(),
        h.ui()[memo].text().find("other").unwrap() + "other".len()
    );
    h.press_key(Key::Tab, Modifiers::NONE);
    let (start, end) = h.ui()[memo].selection();
    assert_eq!(start, end, "the last Tab leaves the template fields");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[memo].hint_open());
}
