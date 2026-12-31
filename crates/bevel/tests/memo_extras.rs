//! `Memo` extras added for the EO Studio quest editor: byte-offset caret API, undoable
//! programmatic text edits, inline chips, completion items that replace a wider range or act
//! without inserting, custom item pictures, automatic punctuation triggers and signature docs.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Chip, Color, CompletionContext, CompletionItem, CompletionKind, CompletionStyle,
    Font, Handle, Image, Key, Memo, Modifiers, ScrollBars, Signature, SignatureContext, Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(String),
    Accepted(String),
}

struct App {
    memo: Handle<Memo<Msg>>,
    changes: Vec<String>,
    accepted: Vec<String>,
}

fn ref_items(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    let mut items = Vec::new();
    if context.text.contains("SetMap") {
        items.push(
            CompletionItem::new("Pick on map…", CompletionKind::Keyword)
                .detail("Choose a tile")
                .without_insert(),
        );
    }
    if context.text.contains("@it") || context.trigger == bevel::CompletionTrigger::Auto {
        let pixels = [255u8, 0, 0, 255];
        let icon = Image::from_rgba(2, 2, pixels.repeat(4)).expect("icon");
        items.push(
            CompletionItem::new("@item:gold", CompletionKind::Field)
                .detail("Gold")
                .match_text("item:gold")
                .replace_range(0, context.text.chars().count())
                .image(icon),
        );
    }
    items
}

fn signature_source(context: &SignatureContext<'_>) -> Vec<Signature> {
    if context.name == "AddNpcText" {
        vec![
            Signature::new("AddNpcText")
                .parameter("npc: npc_behavior")
                .parameter("text: string")
                .doc("AddNpcText (original, eqf) — Add a page of text."),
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
            .caption("Memo extras")
            .position(0, 0)
            .size(360, 240);
        let memo = form.add(
            Memo::new("")
                .bounds(8, 8, 344, 224)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both)
                .completion_style(CompletionStyle::IntelliSense)
                .completion_source(ref_items)
                .signature_source(signature_source)
                .auto_completion(true)
                .auto_completion_triggers("(, ")
                .on_change(Msg::Changed)
                .on_completion(Msg::Accepted),
        );
        App {
            memo,
            changes: Vec::new(),
            accepted: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Changed(text) => self.changes.push(text),
            Msg::Accepted(text) => self.accepted.push(text),
        }
    }
}

fn harness(text: &str) -> Harness<App> {
    let mut h = Harness::<App>::new(400, 280).expect("a GPU adapter");
    let memo = h.app().memo;
    h.ui()[memo].set_text(text);
    let len = text.chars().count();
    h.ui()[memo].set_caret(len);
    h.focus_widget(memo);
    h
}

#[test]
fn caret_byte_offsets_round_trip_multibyte_text() {
    let mut h = harness("aé");
    let memo = h.app().memo;
    // "a" is 1 byte, "é" is 2 bytes.
    assert_eq!(h.ui()[memo].caret_byte(), 3);
    assert_eq!(h.ui()[memo].byte_at_char(1), 1);
    assert_eq!(h.ui()[memo].byte_at_char(2), 3);
    assert_eq!(h.ui()[memo].char_at_byte(2), 1);
    h.ui()[memo].set_caret_byte(1);
    assert_eq!(h.ui()[memo].caret(), 1);
    assert_eq!(h.ui()[memo].caret_byte(), 1);
    h.ui()[memo].set_caret_byte(2); // inside "é": rounds down to its start
    assert_eq!(h.ui()[memo].caret(), 1);
}

#[test]
fn replace_byte_range_is_undoable_and_sends_no_message() {
    let mut h = harness("state Begin {}");
    let memo = h.app().memo;
    let at = h.ui()[memo].text().find("Begin").expect("Begin in source");
    h.ui()[memo].replace_byte_range(at, at + 5, "Start");
    assert_eq!(h.ui()[memo].text(), "state Start {}");
    assert_eq!(h.ui()[memo].caret_byte(), at + 5);
    assert!(h.ui()[memo].can_undo());
    assert!(h.app().changes.is_empty(), "programmatic edit is silent");
    // Undo through the memo's own single-level undo keeps working.
    h.press_key(Key::Char('z'), command_modifiers());
    assert_eq!(h.ui()[memo].text(), "state Begin {}");
}

#[test]
fn chips_draw_a_pill_without_changing_the_text() {
    let mut h = harness("     ");
    let memo = h.app().memo;
    let background = Color::rgb(0x20_80_c0);
    h.ui()[memo].set_chips(vec![
        Chip::new((0, 0, 5), background).label("chip", Color::rgb(0xff_ff_ff)),
    ]);
    assert_eq!(h.ui()[memo].text(), "     ", "the source text is untouched");
    assert_eq!(h.ui()[memo].chips().len(), 1);
    h.render();
    let widget = h.widget_rect(memo).expect("memo shown");
    let caret = h.ui()[memo].caret_rect_at(0).expect("first cell");
    let pixel = h.render().pixel(
        (widget.x + caret.x + 2).max(0) as u32,
        (widget.y + caret.y + 2).max(0) as u32,
    );
    assert_eq!(
        (pixel[0], pixel[1], pixel[2]),
        (background.r, background.g, background.b),
        "the chip fill covers the source characters"
    );
    h.ui()[memo].clear_chips();
    assert!(h.ui()[memo].chips().is_empty());
}

#[test]
fn completion_item_replaces_a_wider_range_and_keeps_an_icon() {
    let mut h = harness("@it");
    let memo = h.app().memo;
    h.press_key(Key::Char(' '), Modifiers::CTRL);
    assert!(h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].completion_visible_rows(), 1);
    h.render();
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "@item:gold");
    assert_eq!(h.ui()[memo].caret(), "@item:gold".chars().count());
    assert_eq!(h.app().accepted, ["@item:gold"]);
}

#[test]
fn command_completion_item_acts_without_inserting() {
    let mut h = harness("SetMap(1,");
    let memo = h.app().memo;
    // Typing the configured space trigger opens completion automatically with the picker.
    h.type_text(" ");
    assert!(h.ui()[memo].completion_open());
    assert_eq!(h.ui()[memo].completion_selected(), Some("Pick on map…"));
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "SetMap(1, ", "nothing was inserted");
    assert_eq!(h.app().accepted, ["Pick on map…"]);
    assert!(!h.ui()[memo].completion_open());
}

#[test]
fn punctuation_trigger_opens_completion_automatically() {
    let mut h = harness("state begin { action GiveItem");
    let memo = h.app().memo;
    h.type_text("(");
    assert!(
        h.ui()[memo].completion_open(),
        "the configured punctuation trigger opened the list"
    );
    assert_eq!(h.ui()[memo].completion_selected(), Some("@item:gold"));
}

#[test]
fn signature_hint_shows_its_doc_line() {
    let mut h = harness("state begin { action AddNpcText");
    let memo = h.app().memo;
    h.type_text("(");
    assert!(h.ui()[memo].hint_open());
    assert_eq!(h.ui()[memo].hint_argument(), Some(0));
    assert_eq!(
        h.ui()[memo].hint_doc(),
        Some("AddNpcText (original, eqf) — Add a page of text.")
    );
    h.render();
    let hint = h.ui().popup_rect(0).expect("hint popup drawn");
    assert!(
        hint.height >= 16,
        "hint height {} fits two lines",
        hint.height
    );
}
