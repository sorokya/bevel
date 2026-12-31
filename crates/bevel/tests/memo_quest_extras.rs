//! `Memo` toolkit features used by the quest editor: live chip clicks/hover, auto-indent,
//! brace pairs, block indent, comment toggle and snippet completion templates.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Chip, ChipEvent, Color, CompletionContext, CompletionItem, CompletionKind,
    CompletionStyle, Decoration, DecorationStyle, Font, Handle, Key, Memo, Modifiers, Point,
    ScrollBars, Signature, SignatureContext, Tooltip, TooltipOptions, Ui,
    testing::{Harness, command_modifiers},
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
                .with_scroll_bars(ScrollBars::Both)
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
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(std::time::Duration::ZERO)
            .reshow(std::time::Duration::ZERO)
            .autopop(std::time::Duration::ZERO)
            .max_width(0),
    );
    h.pointer_move(center);
    h.run_due_timers();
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
    h.hold(command_modifiers());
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
fn chip_visual_width_refits_text_and_surroundings() {
    let bg = Color::rgb(0xe0_e8_ff);
    let fg = Color::rgb(0x00_00_00);
    let mut h = harness("AA xx BB");
    let memo = h.app().memo;
    let _ = h.render();
    let baseline: Vec<i32> = (0..=8)
        .map(|i| h.ui()[memo].caret_rect_at(i).unwrap().x)
        .collect();
    let source_width = baseline[5] - baseline[3];

    // Wider chip than its two-character source.
    h.ui()[memo].set_chips(vec![
        Chip::new((0, 3, 5), bg).label("a much longer label", fg),
    ]);
    let _ = h.render();
    let x: Vec<i32> = (0..=8)
        .map(|i| h.ui()[memo].caret_rect_at(i).unwrap().x)
        .collect();
    assert_eq!(
        &x[..=3],
        &baseline[..=3],
        "text before a wider chip keeps its positions"
    );
    let chip_width = x[5] - x[3];
    assert!(
        chip_width > source_width + 20,
        "wider chip takes its label width: {chip_width} vs source {source_width}"
    );
    assert_eq!(
        x[6] - x[5],
        baseline[6] - baseline[5],
        "the space after the chip keeps its spacing"
    );
    assert_eq!(
        x[8] - x[5],
        baseline[8] - baseline[5],
        "text after the chip shifts by the chip's visual width"
    );

    // Moving the pointer over the chip does not move anything after it: the arrow area is
    // reserved even when it is hidden.
    let widget = h.widget_rect(memo).unwrap();
    let row = h.ui()[memo].caret_rect_at(3).unwrap();
    h.pointer_move(Point::new(
        widget.x + x[3] + 4,
        widget.y + row.y + row.height / 2,
    ));
    let _ = h.render();
    assert_eq!(
        h.ui()[memo].caret_rect_at(6).unwrap().x,
        x[6],
        "hovering the chip does not shift the text after it"
    );
    let arrow_local = Point::new(x[5] - 3, row.y + row.height / 2);
    let hit = h.ui()[memo].chip_at_point(arrow_local).expect("arrow hit");
    assert!(hit.arrow, "the reserved right edge is the drop-down arrow");
    let left_local = Point::new(x[3] + 3, row.y + row.height / 2);
    let hit = h.ui()[memo]
        .chip_at_point(left_local)
        .expect("chip body hit");
    assert!(!hit.arrow);
    h.pointer_move(Point::new(2, 2));

    // A click after the chip lands in the text behind it, not in the chip.
    let after = h.ui()[memo].caret_rect_at(6).unwrap();
    h.click(Point::new(
        widget.x + after.x + 2,
        widget.y + after.y + after.height / 2,
    ));
    assert!(
        h.ui()[memo].caret() >= 6,
        "click after the chip placed the caret behind it: {}",
        h.ui()[memo].caret()
    );
    assert_eq!(after.x, x[6]);

    // Arrow keys cross the chip to its visual right edge.
    h.focus_widget(memo);
    h.ui()[memo].set_caret(3);
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.ui()[memo].caret(), 5);
    assert_eq!(h.ui()[memo].caret_rect_at(5).unwrap().x, x[5]);

    // A selection after the chip is drawn behind the shifted suffix, not under the chip's
    // old source position.
    h.ui()[memo].set_caret(0);
    let _ = h.render();
    let probe_x = (widget.x + x[6] + 2).max(0) as u32;
    let probe_y = (widget.y + after.y + after.height - 2).max(0) as u32;
    let before_select = h.render().pixel(probe_x, probe_y);
    h.focus_widget(memo);
    h.ui()[memo].set_selection(6, 8);
    let selected_image = h.render();
    let after_select = selected_image.pixel(probe_x, probe_y);
    assert_ne!(
        before_select, after_select,
        "selection band follows text positioned after a wide chip"
    );
    h.ui()[memo].set_caret(0);
    let _ = h.render();

    // Decorations after the chip stay at the text's actual positions.
    h.ui()[memo].set_decorations(vec![
        Decoration::new((0, 6, 8), DecorationStyle::Squiggle(Color::rgb(0xc0_00_00)))
            .hint("suffix mark"),
    ]);
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(std::time::Duration::ZERO)
            .reshow(std::time::Duration::ZERO)
            .autopop(std::time::Duration::ZERO)
            .max_width(0),
    );
    let _ = h.render();
    let suffix = Point::new(widget.x + x[6] + 3, widget.y + after.y + after.height / 2);
    h.pointer_move(suffix);
    h.run_timers_after(std::time::Duration::from_millis(1));
    assert_eq!(
        h.ui().tooltip_text(),
        Some("suffix mark"),
        "squiggle and its hint follow the shifted suffix"
    );
    h.pointer_move(Point::new(2, 2));
    h.ui()[memo].clear_decorations();

    // Narrower chip than its long source token.
    let long_text = "AA LongSourceToken BB";
    h.ui()[memo].set_text(long_text);
    h.ui()[memo].set_caret(0);
    let _ = h.render();
    let long_len = long_text.chars().count();
    let base_long: Vec<i32> = (0..=long_len)
        .map(|i| h.ui()[memo].caret_rect_at(i).unwrap().x)
        .collect();
    let long_source = base_long[18] - base_long[3];
    h.ui()[memo].set_chips(vec![Chip::new((0, 3, 18), bg).label("x", fg)]);
    let _ = h.render();
    let y: Vec<i32> = (0..=long_len)
        .map(|i| h.ui()[memo].caret_rect_at(i).unwrap().x)
        .collect();
    assert_eq!(&y[..=3], &base_long[..=3]);
    let narrow_width = y[18] - y[3];
    assert!(
        narrow_width < long_source,
        "narrower chip shrinks its source token: {narrow_width} vs {long_source}"
    );
    assert_eq!(
        y[long_len] - y[18],
        base_long[long_len] - base_long[18],
        "text after a narrower chip keeps its spacing"
    );
    let after = h.ui()[memo].caret_rect_at(19).unwrap();
    let widget = h.widget_rect(memo).unwrap();
    h.click(Point::new(
        widget.x + after.x + 2,
        widget.y + after.y + after.height / 2,
    ));
    assert!(
        h.ui()[memo].caret() >= 19,
        "click after the narrower chip lands in the text behind it"
    );

    // Long-line horizontal scrolling accounts for a wider chip at the end of the line.
    let long_line = format!("AA xx {}", "B".repeat(140));
    h.ui()[memo].set_text(&long_line);
    h.ui()[memo].set_caret(long_line.chars().count());
    h.ui()[memo].clear_chips();
    h.focus_widget(memo);
    let _ = h.render();
    let scrolled_without = h.ui()[memo].scroll_position().x;
    h.ui()[memo].set_chips(vec![
        Chip::new((0, 3, 5), bg).label("a much longer label", fg),
    ]);
    h.ui()[memo].set_caret(long_line.chars().count());
    let _ = h.render();
    let scrolled_with = h.ui()[memo].scroll_position().x;
    assert!(
        scrolled_with > scrolled_without + 20,
        "long-line scroll range includes the chip's visual width: {scrolled_with} vs {scrolled_without}"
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
    h.ui()[memo].set_selection(0, 7);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "\tone\n\ttwo");
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(h.ui()[memo].text(), "one\ntwo");

    // Ctrl+/ comments and uncomments the selected lines.
    h.ui()[memo].set_text("one\ntwo");
    h.ui()[memo].set_selection(0, 7);
    h.press_key(Key::Char('/'), command_modifiers());
    assert_eq!(h.ui()[memo].text(), "// one\n// two");
    h.press_key(Key::Char('/'), command_modifiers());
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
