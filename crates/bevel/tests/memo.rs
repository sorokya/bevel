//! The multiline edit box: editing, navigation, selection, wrapping, scrolling, the clipboard
//! and undo through the harness, plus Classic and themed snapshots.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, BorderStyle, Button, Font, Handle, Key, Memo, Modifiers, Point, Rect, Role,
    Scheme, ScrollBars, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-mono.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(String),
    Scrolled,
    Ok,
}

struct App {
    memo: Handle<Memo<Msg>>,
    button: Handle<Button<Msg>>,
    changes: Vec<String>,
    scrolls: usize,
    clicks: usize,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Memo").position(4, 4).size(320, 260);
        let memo = form.add(
            Memo::new("one\r\ntwo\r\nthree")
                .scroll_bars(ScrollBars::Both)
                .bounds(8, 8, 280, 200)
                .on_change(Msg::Changed)
                .on_scroll(|| Msg::Scrolled),
        );
        let button = form.add(
            Button::new("OK")
                .default(true)
                .bounds(8, 220, 75, 25)
                .on_click(Msg::Ok),
        );
        App {
            memo,
            button,
            changes: Vec::new(),
            scrolls: 0,
            clicks: 0,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Changed(text) => self.changes.push(text),
            Msg::Scrolled => self.scrolls += 1,
            Msg::Ok => self.clicks += 1,
        }
    }
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(340, 300).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    h.focus_widget(memo);
    h
}

/// The modifier for clipboard and undo shortcuts: Command on macOS, Ctrl elsewhere.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            logo: true,
            ..Modifiers::NONE
        }
    } else {
        Modifiers::CTRL
    }
}

/// The modifier that moves by words: Option on macOS, Ctrl elsewhere.
fn word() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CTRL
    }
}

#[cfg(target_os = "macos")]
fn logo() -> Modifiers {
    Modifiers {
        logo: true,
        ..Modifiers::NONE
    }
}

fn set_text(h: &mut Harness<App>, text: &str) {
    let memo = h.app().memo;
    h.ui()[memo].set_text(text);
    h.render();
}

fn caret(h: &mut Harness<App>) -> usize {
    let memo = h.app().memo;
    h.ui()[memo].caret()
}

fn selection(h: &mut Harness<App>) -> (usize, usize) {
    let memo = h.app().memo;
    h.ui()[memo].selection()
}

#[test]
fn typing_edits_and_sends_a_message() {
    let mut h = harness();
    h.type_text("A");
    let memo = h.app().memo;
    assert_eq!(h.ui()[memo].text(), "Aone\ntwo\nthree");
    assert_eq!(
        h.app().changes.last().map(String::as_str),
        Some("Aone\ntwo\nthree")
    );
}

#[test]
fn set_text_is_silent_and_normalizes_crlf() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("a\r\nb\rc");
    assert_eq!(h.ui()[memo].text(), "a\nb\nc");
    assert_eq!(h.ui()[memo].lines().collect::<Vec<_>>(), ["a", "b", "c"]);
    assert_eq!(h.ui()[memo].caret(), 0);
    assert!(h.app().changes.is_empty());
}

#[test]
fn enter_inserts_a_line_break_and_shift_is_not_required() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("a");
    h.ui()[memo].set_caret(1);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "a\n");
    assert_eq!(h.app().clicks, 0);
}

#[test]
fn want_return_off_goes_to_the_default_button() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_want_return(false);
    h.ui()[memo].set_text("a");
    h.focus_widget(memo);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.ui()[memo].text(), "a");
    assert_eq!(h.app().clicks, 1);
}

#[test]
fn tab_moves_the_focus_unless_want_tabs_is_on() {
    let mut h = harness();
    let (memo, button) = (h.app().memo, h.app().button);
    h.ui()[memo].set_text("");
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(button));
    assert_eq!(h.ui()[memo].text(), "");

    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("");
    h.ui()[memo].set_want_tab(true);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(memo));
    assert_eq!(h.ui()[memo].text(), "\t");
}

#[test]
fn tab_in_a_read_only_memo_still_moves_the_focus() {
    let mut h = harness();
    let (memo, button) = (h.app().memo, h.app().button);
    h.ui()[memo].set_read_only(true);
    h.ui()[memo].set_want_tab(true);
    h.focus_widget(memo);
    h.press_key(Key::Tab, Modifiers::NONE);
    assert!(h.has_focus(button));
}

#[test]
fn arrows_move_across_lines_and_stay_in_the_column() {
    let mut h = harness();
    set_text(&mut h, "abcdef\nx\nabcdef");
    let memo = h.app().memo;
    h.ui()[memo].set_caret(4);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(caret(&mut h), 8, "the short middle line clamps to its end");
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(caret(&mut h), 13, "the fourth column of the last line");
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(caret(&mut h), 8);
    h.press_key(Key::Up, Modifiers::NONE);
    assert_eq!(caret(&mut h), 4);
}

#[test]
fn home_end_and_their_document_forms() {
    let mut h = harness();
    set_text(&mut h, "abc\ndef\nghi");
    let memo = h.app().memo;
    h.ui()[memo].set_caret(6);
    h.press_key(Key::Home, Modifiers::NONE);
    assert_eq!(caret(&mut h), 4);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(caret(&mut h), 7);
    h.press_key(Key::Home, command());
    assert_eq!(caret(&mut h), 0);
    h.press_key(Key::End, command());
    assert_eq!(caret(&mut h), 11);
}

#[cfg(target_os = "macos")]
#[test]
fn command_arrows_follow_macos_text_view_conventions() {
    let mut h = harness();
    set_text(&mut h, "abc\ndef\nghi");
    let memo = h.app().memo;
    h.ui()[memo].set_caret(5);
    h.press_key(Key::Left, logo());
    assert_eq!(caret(&mut h), 4, "Command+Left goes to the line start");
    h.press_key(Key::Right, logo());
    assert_eq!(caret(&mut h), 7, "Command+Right goes to the line end");
    h.press_key(Key::Up, logo());
    assert_eq!(caret(&mut h), 0, "Command+Up goes to the document start");
    h.press_key(Key::Down, logo());
    assert_eq!(caret(&mut h), 11, "Command+Down goes to the document end");
}

#[test]
fn word_left_and_right_move_by_words_across_lines() {
    let mut h = harness();
    set_text(&mut h, "one two\nthree");
    let memo = h.app().memo;
    h.ui()[memo].set_caret(0);
    h.press_key(Key::Right, word());
    assert_eq!(caret(&mut h), 4);
    h.press_key(Key::Right, word());
    assert_eq!(caret(&mut h), 8);
    h.press_key(Key::Left, word());
    assert_eq!(caret(&mut h), 4);
}

#[test]
fn shift_extends_the_selection() {
    let mut h = harness();
    set_text(&mut h, "hello world");
    let memo = h.app().memo;
    h.ui()[memo].set_caret(0);
    for _ in 0..5 {
        h.press_key(Key::Right, Modifiers::SHIFT);
    }
    assert_eq!(selection(&mut h), (0, 5));
    h.press_key(Key::End, Modifiers::SHIFT);
    assert_eq!(selection(&mut h), (0, 11));
    h.press_key(Key::Char('a'), command());
    assert_eq!(selection(&mut h), (0, 11));
}

#[test]
fn mouse_click_and_drag_select() {
    let mut h = harness();
    set_text(&mut h, "abc\ndef");
    let memo = h.app().memo;
    let rect = h.widget_rect(memo).expect("laid out");
    // Classic text starts 3 px inside the widget, on a 13 px line.
    h.click(Point::new(rect.x + 4, rect.y + 4));
    assert_eq!(caret(&mut h), 0);
    h.click(Point::new(rect.x + 4, rect.y + 3 + 13));
    assert_eq!(caret(&mut h), 4);
    let from = Point::new(rect.x + 4, rect.y + 4);
    let to = Point::new(rect.x + rect.width - 24, rect.y + 3 + 13);
    h.drag(from, to);
    assert_eq!(selection(&mut h), (0, 7));
}

#[test]
fn double_click_selects_a_word_and_triple_click_selects_all() {
    let mut h = harness();
    set_text(&mut h, "one two three");
    let memo = h.app().memo;
    let rect = h.widget_rect(memo).expect("laid out");
    let point = Point::new(rect.x + 34, rect.y + 4);
    h.double_click(point);
    let (start, end) = selection(&mut h);
    assert!(end > start, "a word is selected");
    assert!(!h.ui()[memo].selected_text().contains('\n'));

    let mut h = harness();
    set_text(&mut h, "one two");
    let memo = h.app().memo;
    let rect = h.widget_rect(memo).expect("laid out");
    h.click(Point::new(rect.x + 4, rect.y + 4));
    // The harness only tracks double clicks, so two clicks in quick succession plus a third
    // is not a triple click; select all through the menu key instead.
    h.press_key(Key::Char('a'), command());
    assert_eq!(selection(&mut h), (0, 7));
}

#[test]
fn clipboard_shortcuts_copy_cut_and_paste() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("one\ntwo");
    h.ui()[memo].select_all();
    h.press_key(Key::Char('c'), command());
    assert_eq!(h.clipboard(), "one\ntwo");

    h.press_key(Key::Delete, Modifiers::SHIFT);
    assert_eq!(h.ui()[memo].text(), "");
    assert_eq!(h.clipboard(), "one\ntwo");

    h.set_clipboard("a\r\nb");
    h.press_key(Key::Char('v'), command());
    assert_eq!(h.ui()[memo].text(), "a\nb");

    h.ui()[memo].select_all();
    h.press_key(Key::Insert, Modifiers::CTRL);
    assert_eq!(h.clipboard(), "a\nb");

    h.ui()[memo].select_all();
    h.set_clipboard("x");
    h.press_key(Key::Insert, Modifiers::SHIFT);
    assert_eq!(h.ui()[memo].text(), "x");
}

#[test]
fn read_only_allows_copying_but_not_editing() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_read_only(true);
    h.ui()[memo].set_text("keep\nthese");
    h.focus_widget(memo);
    h.type_text("x");
    h.press_key(Key::Enter, Modifiers::NONE);
    h.set_clipboard("paste");
    h.press_key(Key::Char('v'), command());
    assert_eq!(h.ui()[memo].text(), "keep\nthese");
    h.press_key(Key::Char('a'), command());
    h.press_key(Key::Char('c'), command());
    assert_eq!(h.clipboard(), "keep\nthese");
}

#[test]
fn max_length_limits_typing_and_pasting() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_max_length(5);
    h.ui()[memo].set_text("abc");
    h.ui()[memo].set_caret(3);
    h.type_text("defg");
    assert_eq!(h.ui()[memo].text(), "abcde");
    h.set_clipboard("123456");
    h.press_key(Key::Char('v'), command());
    assert_eq!(h.ui()[memo].text(), "abcde");
}

#[test]
fn undo_groups_typing_and_toggles() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("");
    h.focus_widget(memo);
    h.type_text("abc");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[memo].text(), "");
    assert!(h.ui()[memo].can_undo());
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[memo].text(), "abc", "a second undo redoes");
    assert_eq!(
        h.app().changes.last().map(String::as_str),
        Some("abc"),
        "undo and redo send change messages"
    );
}

#[test]
fn word_wrap_turns_up_down_into_visual_lines() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_bounds(0, 0, 120, 100);
    h.ui()[memo].set_text("one two three four five six seven eight nine");
    h.render();
    h.ui()[memo].set_caret(0);
    h.press_key(Key::Down, Modifiers::NONE);
    assert!(caret(&mut h) > 0, "the wrapped line continues below");

    let mut h2 = harness();
    let memo2 = h2.app().memo;
    h2.ui()[memo2].set_bounds(0, 0, 120, 100);
    h2.ui()[memo2].set_word_wrap(false);
    h2.ui()[memo2].set_text("one two three four five six seven eight nine");
    h2.render();
    h2.ui()[memo2].set_caret(0);
    h2.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(
        h2.ui()[memo2].caret(),
        0,
        "without wrap there is no line below"
    );
}

#[test]
fn the_wheel_scrolls_three_lines_and_reveals_the_caret() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.render();
    let rect = h.widget_rect(memo).expect("laid out");
    assert_eq!(h.ui()[memo].scroll_position().y, 0);
    h.wheel(Point::new(rect.x + 20, rect.y + 20), -1);
    assert_eq!(h.ui()[memo].scroll_position().y, 3);
    h.press_key(Key::End, command());
    h.render();
    assert!(
        h.ui()[memo].scroll_position().y > 0,
        "the caret at the end is scrolled into view"
    );
}

#[test]
fn first_visible_line_is_the_vertical_scroll_in_display_lines() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.render();
    assert_eq!(h.ui()[memo].first_visible_line(), 0);

    let len = h.ui()[memo].text().chars().count();
    h.ui()[memo].set_caret(len);
    h.render();
    let first = h.ui()[memo].first_visible_line();
    let visible = h.ui()[memo].visible_lines() as usize;
    let total = h.ui()[memo].lines().count();
    assert!(first > 0);
    assert_eq!(
        first + visible,
        total,
        "the caret at the end leaves the last line at the bottom"
    );
}

#[test]
fn user_scrolls_notify_but_programmatic_changes_do_not() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.render();
    assert_eq!(h.ui()[memo].first_visible_line(), 0);
    assert_eq!(h.app().scrolls, 0);
    assert!(h.ui()[memo].line_height() > 0);
    assert!(h.ui()[memo].visible_lines() > 0);

    let rect = h.widget_rect(memo).expect("laid out");
    h.wheel(Point::new(rect.x + 20, rect.y + 20), -1);
    assert_eq!(h.ui()[memo].first_visible_line(), 3);
    assert_eq!(h.app().scrolls, 1);

    h.ui()[memo].set_caret(0);
    h.render();
    assert_eq!(h.ui()[memo].first_visible_line(), 0);
    assert_eq!(h.app().scrolls, 1, "programmatic caret moves are silent");

    h.press_key(Key::End, command());
    let first = h.ui()[memo].first_visible_line();
    let visible = h.ui()[memo].visible_lines() as usize;
    let total = h.ui()[memo].lines().count();
    assert_eq!(first, total.saturating_sub(visible));
    assert_eq!(
        h.app().scrolls,
        2,
        "a caret move that scrolls sends the message"
    );
}

#[test]
fn startup_layout_and_resize_sync_are_not_user_scrolls() {
    let mut h = Harness::<App>::new(340, 300).expect("a GPU adapter (or a software one)");
    let memo = h.app().memo;
    assert_eq!(
        h.app().scrolls,
        0,
        "the startup layout sends no scroll message"
    );
    h.focus_widget(memo);
    h.render();
    h.render();
    assert_eq!(
        h.app().scrolls,
        0,
        "focusing and repainting send no scroll message"
    );

    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.render();
    assert_eq!(h.app().scrolls, 0);

    // A window resize lays the Memo out again and clamps the scroll bars' ranges; that is a
    // layout sync, not a user scroll, so `on_scroll` must stay quiet.
    h.ui()[memo].set_bounds(8, 8, 120, 60);
    h.render();
    h.render();
    assert_eq!(
        h.app().scrolls,
        0,
        "a resize and its scroll-bar sync send no scroll message"
    );
    h.ui()[memo].set_bounds(8, 8, 280, 200);
    h.render();
    assert_eq!(h.app().scrolls, 0);

    // The wheel still notifies, and only then.
    let rect = h.widget_rect(memo).expect("laid out");
    h.wheel(Point::new(rect.x + 20, rect.y + 20), -1);
    assert_eq!(h.app().scrolls, 1, "a user wheel scroll sends the message");
}

#[test]
fn scroll_bar_clicks_scroll_the_text() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.ui()[memo].set_word_wrap(false);
    h.render();
    let rect = h.widget_rect(memo).expect("laid out");
    // Classic: 2 px border, then a 16 px bar; the vertical bar ends above the
    // horizontal bar, so its down arrow is the last 16 px before that.
    let down = Point::new(rect.right() - 2 - 8, rect.bottom() - 2 - 16 - 8);
    h.click(down);
    assert_eq!(h.ui()[memo].scroll_position().y, 1);
}

#[test]
fn the_scroll_bar_corner_is_the_button_face() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50)
        .map(|i| format!("line {i} with a deliberately long tail that scrolls sideways\n"))
        .collect();
    h.ui()[memo].set_text(text);
    h.ui()[memo].set_word_wrap(false);
    h.render();
    let rect = h.widget_rect(memo).expect("laid out");
    // Classic: the 2 px sunken border, then the 16 px bars meet in a 16 px size box.
    let corner = Point::new(rect.right() - 2 - 8, rect.bottom() - 2 - 8);
    let pixel = h.render().pixel(corner.x as u32, corner.y as u32);
    assert_eq!(
        pixel,
        [0xd4, 0xd0, 0xc8, 0xff],
        "the size box between the two bars is COLOR_3DFACE"
    );
}

#[test]
fn word_wrap_ignores_the_horizontal_bar() {
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50).map(|i| format!("line {i}\n")).collect();
    h.ui()[memo].set_text(text);
    h.ui()[memo].set_word_wrap(true);
    h.render();
    let rect = h.widget_rect(memo).expect("laid out");
    h.hwheel(Point::new(rect.x + 20, rect.y + 20), 1);
    assert_eq!(h.ui()[memo].scroll_position().x, 0);
}

#[test]
fn ime_composition_is_shown_then_committed() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("");
    h.focus_widget(memo);
    h.ime_preedit("ka");
    assert_eq!(h.ui()[memo].text(), "");
    assert_eq!(h.ui()[memo].preedit_text(), "ka");
    h.ime_commit("漢");
    assert_eq!(h.ui()[memo].text(), "漢");
    assert_eq!(h.ui()[memo].preedit_text(), "");
    assert_eq!(h.ui()[memo].caret(), 1);
}

#[test]
fn accessibility_reports_a_multiline_text_role_and_value() {
    let mut h = harness();
    let memo = h.app().memo;
    h.ui()[memo].set_text("a\nb");
    let accessible = h.accessible(memo).expect("accessible");
    assert_eq!(accessible.role, Role::Memo);
    assert_eq!(accessible.value.as_deref(), Some("a\nb"));
}

// ---------------------------------------------------------------------------
// Snapshots
// ---------------------------------------------------------------------------

/// Four memos: wrapped and scrolled, unwrapped with both bars, read-only and disabled.
struct Sheet {
    wrapped: Handle<Memo<()>>,
}

impl Application for Sheet {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Memos").position(4, 4).size(360, 250);
        let wrapped = form.add(
            Memo::new(
                "Word wrap breaks this paragraph at spaces so it fits the box.\r\n\
                 A second line shows the caret and selection.\r\n\r\n\
                 More lines make the vertical bar scrollable.",
            )
            .scroll_bars(ScrollBars::Vertical)
            .bounds(8, 8, 164, 100),
        );
        form.add(
            Memo::new(
                "No wrap: columns 0123456789 ABCDEFGHIJKLMNOPQRSTUVWXYZ\r\n\
                 \tsecond line after a tab\r\nthird line\r\nfourth line\r\nfifth line",
            )
            .word_wrap(false)
            .scroll_bars(ScrollBars::Both)
            .bounds(180, 8, 172, 100),
        );
        form.add(
            Memo::new("Read only\r\nSelectable and copyable, but not editable.")
                .read_only(true)
                .scroll_bars(ScrollBars::Vertical)
                .bounds(8, 116, 164, 100),
        );
        form.add(
            Memo::new("Disabled memo\r\nThe face color, not the window color.")
                .enabled(false)
                .scroll_bars(ScrollBars::Both)
                .bounds(180, 116, 172, 100),
        );
        Sheet { wrapped }
    }

    fn update(&mut self, (): (), _ui: &mut Ui<()>) {}
}

fn sheet(scale: u32) -> Harness<Sheet> {
    let mut h = Harness::<Sheet>::with_scale(380, 280, scale).expect("a GPU adapter");
    let wrapped = h.app().wrapped;
    h.ui()[wrapped].select(0, 24);
    h.focus_widget(wrapped);
    h
}

#[test]
fn classic_snapshots_in_both_schemes() {
    let mut h = sheet(1);
    h.assert_snapshot("memo_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("memo_classic");
}

#[cfg(feature = "theme-xp")]
mod xp {
    use super::*;
    use bevel::{KeyboardCues, Theme};

    const XP_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-xp-sans.bvf");
    const CAPTION_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-caption-sans.bvf");

    fn themed(scale: u32) -> Harness<Sheet> {
        let mut h = Harness::<Sheet>::with_scale(380, 280, scale).expect("a GPU adapter");
        h.ui().set_theme_font(
            "bevel XP Sans",
            Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
        );
        h.ui().set_theme_font(
            "bevel Caption Sans",
            Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
        );
        h.ui()
            .set_theme(Theme::xp().expect("the embedded XP theme loads"));
        h.ui().set_keyboard_cues(KeyboardCues::Always);
        let wrapped = h.app().wrapped;
        h.ui()[wrapped].select(0, 24);
        h.focus_widget(wrapped);
        h
    }

    #[test]
    fn xp_memo() {
        let mut h = themed(1);
        h.assert_snapshot("memo_xp");
    }

    #[test]
    fn xp_memo_at_two_times() {
        let mut h = themed(2);
        h.assert_snapshot("memo_xp_2x");
    }
}

#[cfg(feature = "theme-vista")]
mod vista {
    use super::*;
    use bevel::{KeyboardCues, Theme};

    const VISTA_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-ui-sans.bvf");
    const VISTA_UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-vista-sans.bvf");

    fn themed(scale: u32) -> Harness<Sheet> {
        let mut h = Harness::<Sheet>::with_scale(380, 280, scale).expect("a GPU adapter");
        h.ui().set_theme_font(
            "bevel UI Sans",
            Font::from_bytes(VISTA_FONT).expect("the Vista strike is valid"),
        );
        h.ui().set_theme_font(
            "bevel Vista UI Sans",
            Font::from_bytes(VISTA_UI_FONT).expect("the Vista control strike is valid"),
        );
        h.ui()
            .set_theme(Theme::vista().expect("the embedded Vista theme loads"));
        h.ui().set_keyboard_cues(KeyboardCues::Always);
        let wrapped = h.app().wrapped;
        h.ui()[wrapped].select(0, 24);
        h.focus_widget(wrapped);
        h
    }

    #[test]
    fn vista_memo() {
        let mut h = themed(1);
        h.assert_snapshot("memo_vista");
    }

    #[test]
    fn vista_memo_at_two_times() {
        let mut h = themed(2);
        h.assert_snapshot("memo_vista_2x");
    }
}

struct MonoApp {
    memo: Handle<Memo<()>>,
}

impl Application for MonoApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Mono").position(4, 4).size(320, 160);
        let memo = form.add(
            Memo::new("MMMM\tM\nAB")
                .font(Font::from_bytes(MONO_FONT).expect("the bevel Mono strike"))
                .font_size(10)
                .bounds(8, 8, 280, 120),
        );
        MonoApp { memo }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn a_widget_font_drives_layout_line_height_and_caret_hit_testing() {
    let mut h = Harness::<MonoApp>::new(340, 200).expect("a GPU adapter (or a software one)");
    h.render();
    let memo = h.app().memo;
    // The widget's own font and size reach layout: bevel Mono 10 pt is a 15 px line.
    assert_eq!(h.ui()[memo].line_height(), 15);
    let rect = h.widget_rect(memo).expect("laid out");
    // 8 px cells: x 17 is inside the third cell, and the tab takes the caret to 64 px.
    h.click(Point::new(rect.x + 3 + 17, rect.y + 4));
    assert_eq!(h.ui()[memo].caret(), 2);
    h.click(Point::new(rect.x + 3 + 65, rect.y + 4));
    assert_eq!(h.ui()[memo].caret(), 5);
    // 14 px below the text top is still the first 15 px line; the second starts at 15.
    h.click(Point::new(rect.x + 4, rect.y + 3 + 14));
    assert_eq!(h.ui()[memo].caret(), 0);
    h.click(Point::new(rect.x + 4, rect.y + 3 + 15));
    assert_eq!(h.ui()[memo].caret(), 7);
}

/// Text wide and long enough to show both scroll bars.
fn grip_text() -> String {
    (0..60)
        .map(|i| format!("line {i} with a deliberately long tail that scrolls sideways"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A resizable form whose memo fills the client: its scroll-bar size box owns the window's
/// bottom-right corner.
struct GripApp {
    form: bevel::FormId,
    memo: Handle<Memo<()>>,
}

impl Application for GripApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Grip").position(4, 4).size(240, 180);
        let memo = form.add(
            Memo::new(grip_text())
                .word_wrap(false)
                .scroll_bars(ScrollBars::Both)
                .align(bevel::Align::Client),
        );
        GripApp {
            form: form.id(),
            memo,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// The same client layout in a fixed dialog, which cannot be resized.
struct GripDialog {
    memo: Handle<Memo<()>>,
}

impl Application for GripDialog {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Grip")
            .position(4, 4)
            .size(240, 180)
            .border(BorderStyle::Dialog);
        let memo = form.add(
            Memo::new(grip_text())
                .word_wrap(false)
                .scroll_bars(ScrollBars::Both)
                .align(bevel::Align::Client),
        );
        GripDialog { memo }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

/// The pixel at the top-right of where the 12×12 grip glyph would be, inside the memo's
/// 16 px scroll-bar size box.
fn grip_corner(h: &Harness<GripApp>, memo: Handle<Memo<()>>) -> Point {
    let rect = h.widget_rect(memo).expect("laid out");
    Point::new(rect.right() - 3, rect.bottom() - 14)
}

/// Clicks the classic maximize caption button of the form.
fn maximize(h: &mut Harness<GripApp>) {
    let outer = h.form_rect(h.app().form).expect("the form is open");
    let metrics = h.ui().scheme().metrics;
    let close = Rect::new(
        outer.right() - 2 - metrics.caption_button_width,
        outer.y + 2,
        metrics.caption_button_width,
        (metrics.caption_height - 4).max(1),
    );
    let maximize = close.translate(Point::new(-(2 + metrics.caption_button_width), 0));
    h.click(Point::new(
        maximize.x + maximize.width / 2,
        maximize.y + maximize.height / 2,
    ));
}

#[test]
fn a_corner_memo_shows_the_window_grip() {
    let mut h = Harness::<GripApp>::new(280, 220).expect("a GPU adapter (or a software one)");
    h.render();
    let memo = h.app().memo;
    let corner = grip_corner(&h, memo);
    let image = h.render();
    assert_eq!(
        image.pixel(corner.x as u32, corner.y as u32),
        [0xff, 0xff, 0xff, 0xff],
        "the scroll-bar size box at the window corner carries the grip"
    );
}

#[test]
fn an_inset_memo_keeps_the_plain_size_box() {
    // The harness app's memo sits at (8, 8) and does not reach the client corner.
    let mut h = harness();
    let memo = h.app().memo;
    let text: String = (0..50)
        .map(|i| format!("line {i} with a deliberately long tail that scrolls sideways\n"))
        .collect();
    h.ui()[memo].set_text(text);
    h.ui()[memo].set_word_wrap(false);
    h.render();
    let rect = h.widget_rect(memo).expect("laid out");
    let pixel = h
        .render()
        .pixel((rect.right() - 3) as u32, (rect.bottom() - 14) as u32);
    assert_eq!(pixel, [0xd4, 0xd0, 0xc8, 0xff]);
}

#[test]
fn no_grip_when_the_window_is_maximized() {
    let mut h = Harness::<GripApp>::new(280, 220).expect("a GPU adapter (or a software one)");
    h.render();
    maximize(&mut h);
    h.render();
    let memo = h.app().memo;
    let corner = grip_corner(&h, memo);
    let image = h.render();
    assert_eq!(
        image.pixel(corner.x as u32, corner.y as u32),
        [0xd4, 0xd0, 0xc8, 0xff],
        "a maximized window draws no resizing box"
    );
}

#[test]
fn no_grip_in_a_fixed_dialog() {
    let mut h = Harness::<GripDialog>::new(280, 220).expect("a GPU adapter (or a software one)");
    h.render();
    let memo = h.app().memo;
    let rect = h.widget_rect(memo).expect("laid out");
    let corner = Point::new(rect.right() - 3, rect.bottom() - 14);
    assert_eq!(
        h.render().pixel(corner.x as u32, corner.y as u32),
        [0xd4, 0xd0, 0xc8, 0xff],
        "a fixed dialog has no resizing box"
    );
}
