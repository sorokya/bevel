//! Code insight: the completion list and the parameter hint (C++Builder's Code Insight and
//! VS.NET's IntelliSense), driven through the harness.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
use bevel::Theme;
use bevel::{
    Application, CompletionContext, CompletionItem, CompletionKind, CompletionStyle, Font, Handle,
    Key, Memo, Modifiers, Point, Rect, Signature, SignatureContext, Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(String),
    Caret(usize),
    Accepted(String),
}

struct Editor {
    memo: Handle<Memo<Msg>>,
    changes: Vec<String>,
    carets: Vec<usize>,
    accepted: Vec<String>,
}

/// The fake members of a `Button1`: enough to filter, navigate and commit.
fn button_members() -> Vec<CompletionItem> {
    vec![
        CompletionItem::new("Caption", CompletionKind::Property).detail("String"),
        CompletionItem::new("Enabled", CompletionKind::Property).detail("bool"),
        CompletionItem::new("Left", CompletionKind::Property).detail("int"),
        CompletionItem::new("SetFocus", CompletionKind::Method).detail("void"),
        CompletionItem::new("Click", CompletionKind::Method).detail("void"),
        CompletionItem::new("Visible", CompletionKind::Property).detail("bool"),
    ]
}

fn completion_source(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    match context.trigger {
        bevel::CompletionTrigger::Template => vec![
            CompletionItem::new("for", CompletionKind::Template)
                .detail("for loop")
                .insert("for (int i = 0; i < count; i++) {\n    \n}")
                .caret(38),
            CompletionItem::new("if", CompletionKind::Template)
                .insert("if (condition) {\n    \n}")
                .caret(20),
        ],
        _ => match context.receiver {
            Some("Button1") => button_members(),
            _ => Vec::new(),
        },
    }
}

fn signature_source(context: &SignatureContext<'_>) -> Vec<Signature> {
    match context.name {
        "SetBounds" => vec![
            Signature::new("SetBounds")
                .parameter("int left")
                .parameter("int top")
                .parameter("int width")
                .parameter("int height"),
            Signature::new("SetBounds")
                .parameter("const Rect& bounds")
                .parameter("int flags"),
        ],
        "Message" => vec![Signature::new("Message").parameter("const char* text")],
        _ => Vec::new(),
    }
}

impl Application for Editor {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
        let mut form = ui
            .form()
            .caption("Completion")
            .position(0, 0)
            .size(360, 300);
        let memo = form.add(
            Memo::new("")
                .bounds(8, 8, 336, 276)
                .word_wrap(false)
                .with_scroll_bars(bevel::ScrollBars::Both)
                .on_change(Msg::Changed)
                .on_caret(Msg::Caret)
                .on_completion(Msg::Accepted)
                .completion_source(completion_source)
                .signature_source(signature_source),
        );
        Editor {
            memo,
            changes: Vec::new(),
            carets: Vec::new(),
            accepted: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Changed(text) => self.changes.push(text),
            Msg::Caret(index) => self.carets.push(index),
            Msg::Accepted(text) => self.accepted.push(text),
        }
    }
}

fn harness(text: &str) -> Harness<Editor> {
    let mut h = Harness::<Editor>::new(360, 300).expect("a GPU adapter");
    let memo = h.app().memo;
    h.ui()[memo].set_text(text);
    h.ui()[memo].set_caret(text.chars().count());
    h.focus_widget(memo);
    h
}

fn open(h: &mut Harness<Editor>) {
    h.press_key(Key::Char(' '), Modifiers::CTRL);
}

/// The caret's rectangle in the form's client coordinates (the popup's coordinate space).
fn widget_anchor(h: &mut Harness<Editor>, index: usize) -> Rect {
    let memo = h.app().memo;
    let caret = h.ui()[memo]
        .caret_rect_at(index)
        .expect("the caret is inside the text");
    // The memo's own client position in the form, from its known bounds.
    caret.translate(Point::new(8, 8))
}

#[test]
fn typing_an_arrow_opens_the_list_and_enter_commits_the_selected_name() {
    let mut h = harness("Button1-");
    h.type_text(">");
    let memo = h.app().memo;
    assert!(h.ui()[memo].completion_open(), "the arrow opened the list");
    assert_eq!(h.ui()[memo].completion_selected(), Some("Caption"));
    assert_eq!(h.ui()[memo].completion_visible_rows(), 6);

    h.press_key(Key::Enter, Modifiers::NONE);
    assert!(!h.ui()[memo].completion_open(), "Enter closed the list");
    assert_eq!(h.ui()[memo].text(), "Button1->Caption");
    assert_eq!(h.ui()[memo].caret(), "Button1->Caption".len());
    assert_eq!(
        h.app().changes.last().map(String::as_str),
        Some("Button1->Caption")
    );
    assert_eq!(h.app().accepted, ["Caption"]);
}

#[test]
fn typing_filters_by_prefix_and_backspace_past_the_start_closes() {
    let mut h = harness("Button1->");
    open(&mut h);
    let memo = h.app().memo;
    assert!(h.ui()[memo].completion_open());
    h.type_text("Cap");
    assert_eq!(h.ui()[memo].completion_visible_rows(), 1);
    assert_eq!(h.ui()[memo].completion_selected(), Some("Caption"));
    // Backspace keeps filtering until it has eaten the typed prefix.
    h.press_key(Key::Backspace, Modifiers::NONE);
    h.press_key(Key::Backspace, Modifiers::NONE);
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert_eq!(h.ui()[memo].completion_visible_rows(), 6);
    assert!(h.ui()[memo].completion_open());
    // The next Backspace removes the `>` before the word: the caret is now before the list's
    // start, so the list closes and the text loses that character.
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert!(!h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].text(), "Button1-");

    // A character that cannot be in an identifier also ends the list.
    h.type_text(">");
    assert!(h.ui()[memo].completion_open());
    h.type_text(";");
    assert!(!h.ui()[memo].completion_open());
}

#[test]
fn arrows_pages_home_end_and_escape_navigate_the_list() {
    let mut h = harness("Button1->");
    open(&mut h);
    let memo = h.app().memo;
    fn selected(h: &mut Harness<Editor>, memo: Handle<Memo<Msg>>) -> Option<String> {
        h.ui()[memo].completion_selected().map(str::to_owned)
    }
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(selected(&mut h, memo).as_deref(), Some("Enabled"));
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(selected(&mut h, memo).as_deref(), Some("Visible"));
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(selected(&mut h, memo).as_deref(), Some("Caption"));
    h.press_key(Key::PageDown, Modifiers::NONE);
    assert_eq!(
        selected(&mut h, memo).as_deref(),
        Some("Visible"),
        "the page ends"
    );
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(selected(&mut h, memo).as_deref(), Some("Click"));

    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].text(), "Button1->", "Escape changes no text");
    assert_eq!(h.ui()[memo].caret(), "Button1->".len(), "the caret stayed");
}

#[test]
fn clicking_a_row_commits_it() {
    let mut h = harness("Button1->");
    open(&mut h);
    let memo = h.app().memo;
    let popup = h.ui().popup_rect(0).expect("the list is the open popup");
    let shown = h.widget_rect(memo).expect("the memo is shown");
    let origin = shown.origin() - Point::new(8, 8);
    // The second row: the rows start one pixel in, and a Classic row is 13 px.
    h.click(Point::new(
        popup.x + origin.x + 12,
        popup.y + origin.y + 1 + 13 + 6,
    ));
    assert!(!h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].text(), "Button1->Enabled");
}

#[test]
fn the_list_sits_under_the_caret_and_flips_above_near_the_bottom() {
    let mut h = harness("Button1->");
    let memo = h.app().memo;
    open(&mut h);
    h.render();
    let index = h.ui()[memo].caret();
    let caret = widget_anchor(&mut h, index);
    let anchor = h.ui().popup_anchor(0).expect("the list is the open popup");
    let popup = h.ui().popup_rect(0).expect("the list is drawn");
    assert_eq!(anchor, caret, "the popup hangs from the caret's line");
    assert_eq!(popup.x, anchor.x, "the list starts under the caret");
    assert_eq!(popup.y, anchor.bottom(), "below the caret line");
    h.press_key(Key::Escape, Modifiers::NONE);

    // A caret on the last visible line has no room below in the window: the list flips above.
    let lines: Vec<String> = (0..20).map(|n| format!("Button1->{n}")).collect();
    h.ui()[memo].set_text(lines.join("\n"));
    let caret_index = h.ui()[memo].text().chars().count();
    h.ui()[memo].set_caret(caret_index);
    h.ui()[memo].set_selection(caret_index, caret_index);
    open(&mut h);
    assert!(h.ui()[memo].completion_open());
    let anchor = h.ui().popup_anchor(0).expect("the list is the open popup");
    assert_eq!(anchor, widget_anchor(&mut h, caret_index));
    let popup = h.ui().popup_rect(0).expect("the list is drawn");
    assert_eq!(
        popup.bottom(),
        anchor.y,
        "the list flipped above the caret line"
    );
}

#[test]
fn the_parameter_hint_tracks_arguments_and_overloads() {
    let mut h = harness("");
    h.type_text("SetBounds(");
    let memo = h.app().memo;
    assert!(h.ui()[memo].hint_open(), "`(` opened the hint");
    assert_eq!(h.ui()[memo].hint_argument(), Some(0));
    assert_eq!(h.ui()[memo].hint_overload(), Some((0, 2)));
    h.type_text("1, 2");
    assert_eq!(h.ui()[memo].hint_argument(), Some(1));
    h.type_text(", 3");
    assert_eq!(h.ui()[memo].hint_argument(), Some(2));
    // The argument follows the caret back across the second comma.
    for _ in 0..4 {
        h.press_key(Key::Left, Modifiers::NONE);
    }
    assert_eq!(h.ui()[memo].hint_argument(), Some(1));
    for _ in 0..4 {
        h.press_key(Key::Right, Modifiers::NONE);
    }
    assert_eq!(h.ui()[memo].hint_argument(), Some(2));
    // Up/Down show the other overload, and the counter follows.
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(h.ui()[memo].hint_overload(), Some((1, 2)));
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(h.ui()[memo].hint_overload(), Some((0, 2)));
    // A `)` closes the call and the hint.
    h.type_text(")");
    assert!(!h.ui()[memo].hint_open());

    // Escape closes it too, without touching the text.
    h.type_text(" Message(");
    assert!(h.ui()[memo].hint_open());
    let text = h.ui()[memo].text().to_owned();
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.ui()[memo].hint_open());
    assert_eq!(h.ui()[memo].text(), text);
}

#[test]
fn a_hint_without_a_signature_stays_closed() {
    let mut h = harness("");
    h.type_text("unknown(");
    let memo = h.app().memo;
    assert!(!h.ui()[memo].hint_open());
}

#[test]
fn templates_insert_their_body_and_place_the_caret() {
    let mut h = harness("void f() {\n    \n}");
    let memo = h.app().memo;
    let caret = h.ui()[memo].text().find("    \n").expect("the body line") + 4;
    h.ui()[memo].set_caret(caret);
    h.ui()[memo].set_selection(caret, caret);
    h.press_key(Key::Char('j'), command_modifiers());
    assert!(
        h.ui()[memo].completion_open(),
        "Ctrl+J opened the templates"
    );
    assert_eq!(h.ui()[memo].completion_selected(), Some("for"));
    h.press_key(Key::Enter, Modifiers::NONE);
    let text = h.ui()[memo].text().to_owned();
    assert!(text.contains("for (int i = 0; i < count; i++) {"), "{text}");
    assert!(text.contains("    \n}"), "the template body is there");
    assert_eq!(
        h.app().accepted,
        ["for (int i = 0; i < count; i++) {\n    \n}"]
    );
    // The caret sits between the braces, where the item's offset says.
    assert_eq!(h.ui()[memo].caret(), caret + 38);
}

#[test]
fn programmatic_changes_send_no_messages_and_open_nothing() {
    let mut h = harness("");
    let memo = h.app().memo;
    h.ui()[memo].set_text("Button1->Caption");
    h.ui()[memo].set_caret(10);
    h.ui()[memo].set_selection(0, 4);
    h.render();
    assert!(!h.ui()[memo].completion_open());
    assert!(!h.ui()[memo].hint_open());
    assert!(h.app().changes.is_empty());
    assert!(h.app().carets.is_empty());
}

#[test]
fn on_caret_reports_user_moves_only() {
    let mut h = harness("abc");
    let memo = h.app().memo;
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(h.app().carets, [0]);
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.app().carets, [0, 1]);
    h.ui()[memo].set_caret(3);
    assert_eq!(h.app().carets, [0, 1], "a programmatic move is silent");
}

#[test]
fn completion_and_hint_styles_are_configurable() {
    let mut h = harness("Button1->");
    let memo = h.app().memo;
    h.ui()[memo].set_completion_style(CompletionStyle::IntelliSense);
    h.ui()[memo].set_completion_rows(4);
    open(&mut h);
    assert!(h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].completion_visible_rows(), 6);
    h.render();
}

#[test]
fn snapshot_of_the_intellisense_style() {
    let mut h = harness("Button1->");
    let memo = h.app().memo;
    h.ui()[memo].set_completion_style(CompletionStyle::IntelliSense);
    open(&mut h);
    assert!(h.ui()[memo].completion_open());
    h.assert_snapshot("completion_intellisense");
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
fn register_theme_fonts(h: &mut Harness<Editor>, theme: &Theme) {
    h.ui().set_theme(theme.clone());
    for (family, bytes) in [
        ("bevel XP Sans", XP_FONT),
        ("bevel Caption Sans", CAPTION_FONT),
        ("bevel UI Sans", VISTA_FONT),
        ("bevel Vista UI Sans", VISTA_UI_FONT),
    ] {
        h.ui()
            .set_theme_font(family, Font::from_bytes(bytes).expect("valid theme font"));
    }
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn snapshots_of_an_open_completion_list_in_every_theme() {
    for (name, theme) in [
        ("classic", None),
        ("xp", Some(Theme::try_xp().expect("the XP theme"))),
        ("vista", Some(Theme::try_vista().expect("the Vista theme"))),
    ] {
        let mut h = harness("Button1->");
        if let Some(theme) = theme {
            register_theme_fonts(&mut h, &theme);
        }
        open(&mut h);
        h.assert_snapshot(&format!("completion_{name}"));
    }
}

#[cfg(all(feature = "theme-xp", feature = "theme-vista"))]
#[test]
fn snapshots_of_a_parameter_hint_in_every_theme() {
    for (name, theme) in [
        ("classic", None),
        ("xp", Some(Theme::try_xp().expect("the XP theme"))),
        ("vista", Some(Theme::try_vista().expect("the Vista theme"))),
    ] {
        let mut h = harness("");
        if let Some(theme) = theme {
            register_theme_fonts(&mut h, &theme);
        }
        h.type_text("SetBounds(12, ");
        let memo = h.app().memo;
        assert!(h.ui()[memo].hint_open(), "{name}");
        assert_eq!(h.ui()[memo].hint_argument(), Some(1), "{name}");
        h.assert_snapshot(&format!("completion_hint_{name}"));
    }
}
