//! M1 behavior through `bevel::testing::Harness`: containers, keyboard navigation,
//! accelerators, default and cancel buttons, check boxes, radio buttons and the edit box.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, CheckBox, CheckState, Edit, FormId, GroupBox, Handle, Key, Label,
    Modifiers, Panel, Point, RadioButton, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Name(String),
    Bold(bool),
    Size(&'static str),
    Ok,
    Cancel,
    Apply,
    FunctionKey,
}

struct Dialog {
    form: FormId,
    name: Handle<Edit<Msg>>,
    bold: Handle<CheckBox<Msg>>,
    small: Handle<RadioButton<Msg>>,
    medium: Handle<RadioButton<Msg>>,
    large: Handle<RadioButton<Msg>>,
    ok: Handle<Button<Msg>>,
    cancel: Handle<Button<Msg>>,
    apply: Handle<Button<Msg>>,
    log: Vec<Msg>,
}

impl Application for Dialog {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Font").position(10, 10).size(300, 200);
        form = form
            .on_key(|event| (event.pressed && event.key == Key::F(7)).then_some(Msg::FunctionKey));
        form.add(Label::new("&Name:").bounds(8, 11, 40, 13));
        let name = form.add(
            Edit::new("Arial")
                .bounds(56, 8, 140, 21)
                .on_change(Msg::Name),
        );
        let bold = form.add(
            CheckBox::new("&Bold")
                .bounds(8, 36, 80, 17)
                .on_change(Msg::Bold),
        );
        let group = form.add(GroupBox::new("&Size").bounds(8, 58, 140, 82));
        let small = form.add_to(
            group,
            RadioButton::new("S&mall")
                .bounds(8, 16, 100, 17)
                .on_select(Msg::Size("small")),
        );
        let medium = form.add_to(
            group,
            RadioButton::new("Me&dium")
                .bounds(8, 36, 100, 17)
                .checked(true)
                .on_select(Msg::Size("medium")),
        );
        let large = form.add_to(
            group,
            RadioButton::new("&Large")
                .bounds(8, 56, 100, 17)
                .on_select(Msg::Size("large")),
        );
        let panel = form.add(Panel::new().bounds(156, 58, 128, 82));
        let ok = form.add_to(
            panel,
            Button::new("OK")
                .bounds(8, 6, 75, 23)
                .default(true)
                .on_click(Msg::Ok),
        );
        let cancel = form.add_to(
            panel,
            Button::new("Cancel")
                .bounds(8, 30, 75, 23)
                .cancel(true)
                .on_click(Msg::Cancel),
        );
        let apply = form.add_to(
            panel,
            Button::new("&Apply")
                .bounds(8, 54, 75, 23)
                .on_click(Msg::Apply),
        );
        let form = form.id();
        Dialog {
            form,
            name,
            bold,
            small,
            medium,
            large,
            ok,
            cancel,
            apply,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<Dialog> {
    Harness::new(320, 240).expect("a GPU adapter (or a software one)")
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

fn press(harness: &mut Harness<Dialog>, key: Key) {
    harness.press_key(key, Modifiers::NONE);
}

#[test]
fn the_first_tab_stop_has_the_focus_when_the_form_opens() {
    let harness = harness();
    let name = harness.app().name;
    assert!(harness.has_focus(name));
}

#[test]
fn a_form_key_handler_runs_when_the_focused_control_declines_the_key() {
    let mut h = harness();
    let name = h.app().name;
    h.focus_widget(name);
    press(&mut h, Key::F(7));
    assert_eq!(
        h.app().log,
        [Msg::FunctionKey],
        "the tool window's accelerator works while the edit box has focus"
    );
    press(&mut h, Key::F(8));
    assert_eq!(h.app().log, [Msg::FunctionKey], "other keys are declined");
}

#[test]
fn tab_walks_the_tab_order_into_containers_and_wraps() {
    let mut h = harness();
    let app = (
        h.app().bold,
        h.app().medium,
        h.app().ok,
        h.app().cancel,
        h.app().apply,
        h.app().name,
    );
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.0), "the check box");
    press(&mut h, Key::Tab);
    assert!(
        h.has_focus(app.1),
        "only the checked radio button is a tab stop"
    );
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.2));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.3));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.4));
    press(&mut h, Key::Tab);
    assert!(h.has_focus(app.5), "wraps around to the edit box");
    h.press_key(Key::Tab, Modifiers::SHIFT);
    assert!(h.has_focus(app.4), "Shift+Tab goes back");
}

#[test]
fn arrow_keys_move_among_radio_buttons_and_check_them() {
    let mut h = harness();
    let (small, medium, large) = (h.app().small, h.app().medium, h.app().large);
    h.focus_widget(medium);
    press(&mut h, Key::Down);
    assert!(h.has_focus(large));
    assert!(h.ui()[large].is_checked());
    assert!(!h.ui()[medium].is_checked());
    press(&mut h, Key::Down);
    assert!(h.has_focus(small), "wraps within the group box");
    assert!(h.ui()[small].is_checked());
    assert_eq!(h.app().log, [Msg::Size("large"), Msg::Size("small")]);
    h.assert_snapshot("keyboard_radio");
}

#[test]
fn clicking_a_radio_button_unchecks_its_siblings() {
    let mut h = harness();
    let (small, medium) = (h.app().small, h.app().medium);
    h.click_widget(small);
    assert!(h.ui()[small].is_checked());
    assert!(!h.ui()[medium].is_checked());
    // Checking from the app (no message) unchecks the siblings too, as in VCL.
    h.ui()[medium].set_checked(true);
    h.render();
    assert!(!h.ui()[small].is_checked());
    assert_eq!(h.app().log, [Msg::Size("small")]);
}

#[test]
fn alt_accelerators_click_check_and_focus() {
    let mut h = harness();
    let (bold, large, name) = (h.app().bold, h.app().large, h.app().name);
    // Start outside the edit box: on macOS Option+letter types there instead.
    let medium = h.app().medium;
    h.focus_widget(medium);
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert!(h.ui()[bold].is_checked());
    assert!(h.has_focus(bold));
    h.press_key(Key::Char('l'), Modifiers::ALT);
    assert!(h.ui()[large].is_checked());
    h.press_key(Key::Char('a'), Modifiers::ALT);
    // A label's accelerator focuses the edit box after it.
    h.press_key(Key::Char('n'), Modifiers::ALT);
    assert!(h.has_focus(name));
    assert_eq!(
        h.app().log,
        [Msg::Bold(true), Msg::Size("large"), Msg::Apply]
    );
}

#[test]
fn plain_letters_are_accelerators_unless_the_focus_takes_characters() {
    let mut h = harness();
    let (name, bold) = (h.app().name, h.app().bold);
    // The edit box has the focus: 'b' is typed, not an accelerator.
    h.type_text("b");
    assert!(!h.ui()[bold].is_checked());
    assert_eq!(
        h.ui()[name].text(),
        "b",
        "tabbing in selected all; typing replaced it"
    );
    h.focus_widget(bold);
    press(&mut h, Key::Char('a'));
    assert_eq!(h.app().log.last(), Some(&Msg::Apply));
}

#[test]
fn enter_clicks_the_default_button_and_esc_the_cancel_button() {
    let mut h = harness();
    press(&mut h, Key::Enter);
    press(&mut h, Key::Escape);
    assert_eq!(h.app().log, [Msg::Ok, Msg::Cancel]);
}

#[test]
fn a_focused_button_takes_over_enter_and_the_default_outline() {
    let mut h = harness();
    let apply = h.app().apply;
    h.focus_widget(apply);
    press(&mut h, Key::Enter);
    assert_eq!(h.app().log, [Msg::Apply]);
    h.assert_snapshot("keyboard_focused_button");
}

#[test]
fn space_clicks_buttons_and_toggles_check_boxes() {
    let mut h = harness();
    let (bold, cancel) = (h.app().bold, h.app().cancel);
    h.focus_widget(bold);
    press(&mut h, Key::Space);
    h.focus_widget(cancel);
    press(&mut h, Key::Space);
    assert_eq!(h.app().log, [Msg::Bold(true), Msg::Cancel]);
}

#[test]
fn disabled_widgets_are_skipped() {
    let mut h = harness();
    let (bold, medium) = (h.app().bold, h.app().medium);
    h.ui()[bold].set_enabled(false);
    press(&mut h, Key::Tab);
    assert!(h.has_focus(medium));
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert!(!h.ui()[bold].is_checked());
}

#[test]
fn keyboard_cues_appear_once_the_keyboard_is_used() {
    let mut h = harness();
    h.assert_snapshot("cues_hidden");
    press(&mut h, Key::Tab);
    // Tab reveals focus rectangles; Alt reveals underlines.
    h.press_key(Key::Alt, Modifiers::ALT);
    h.assert_snapshot("cues_shown");
}

#[test]
fn edit_typing_selection_and_undo() {
    let mut h = harness();
    let name = h.app().name;
    // Tabbing in selected everything, so typing replaces it.
    h.type_text("Times");
    assert_eq!(h.ui()[name].text(), "Times");
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::SHIFT);
    h.press_key(Key::Right, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].selected_text(), "Ti");
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert_eq!(h.ui()[name].text(), "mes");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[name].text(), "Times");
    h.press_key(Key::Char('z'), command());
    assert_eq!(h.ui()[name].text(), "mes", "a second undo redoes");
    let changes = h
        .app()
        .log
        .iter()
        .filter(|m| matches!(m, Msg::Name(_)))
        .count();
    assert_eq!(changes, 8, "every user change is reported");
}

#[test]
fn edit_clipboard() {
    let mut h = harness();
    let name = h.app().name;
    let command = command();
    h.press_key(Key::Char('c'), command);
    assert_eq!(h.clipboard(), "Arial");
    h.press_key(Key::End, Modifiers::NONE);
    h.set_clipboard("ic\nignored");
    h.press_key(Key::Char('v'), command);
    assert_eq!(
        h.ui()[name].text(),
        "Arialic",
        "pastes up to the line break"
    );
    h.press_key(Key::Home, Modifiers::NONE);
    h.press_key(Key::End, Modifiers::SHIFT);
    h.press_key(Key::Delete, Modifiers::SHIFT);
    assert_eq!(h.ui()[name].text(), "");
    assert_eq!(h.clipboard(), "Arialic", "Shift+Del cuts");
}

#[test]
fn option_letters_type_in_text_boxes_on_macos_only() {
    let mut h = harness();
    let (name, bold) = (h.app().name, h.app().bold);
    h.press_key(Key::Char('b'), Modifiers::ALT);
    assert_eq!(h.ui()[bold].is_checked(), !cfg!(target_os = "macos"));
    assert_eq!(h.has_focus(name), cfg!(target_os = "macos"));
}

#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "Option+N types in the edit box on macOS"
)]
fn an_accelerator_onto_the_focused_edit_box_selects_its_text() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[name].selected_text(), "");
    h.press_key(Key::Char('n'), Modifiers::ALT);
    assert_eq!(h.ui()[name].selected_text(), "Arial");
}

#[test]
fn edit_mouse_selection() {
    let mut h = harness();
    let name = h.app().name;
    h.ui()[name].set_text("one two three");
    let rect = h.widget_rect(name).unwrap();
    // Double-clicking the second word selects it and the space after it.
    let x = rect.x + 3 + 30;
    h.double_click(Point::new(x, rect.y + 10));
    assert_eq!(h.ui()[name].selected_text(), "two ");
    // Click then drag selects a range.
    h.drag(
        Point::new(rect.x + 4, rect.y + 10),
        Point::new(rect.x + 3 + 21, rect.y + 10),
    );
    assert_eq!(h.ui()[name].selected_text(), "one ");
    h.assert_snapshot("edit_selection");
}

#[test]
fn ime_composition_shows_at_the_caret_and_commits() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.ime_preedit("ka");
    assert_eq!(
        h.ui()[name].text(),
        "Arial",
        "composition text isn't committed"
    );
    assert_eq!(h.ui()[name].preedit_text(), "ka", "the preedit is shown");
    h.ime_commit("か");
    assert_eq!(h.ui()[name].text(), "Arialか");
    assert_eq!(h.ui()[name].preedit_text(), "", "the preedit is cleared");
    assert_eq!(h.ui()[name].caret(), 6);
}

#[test]
fn an_empty_preedit_cancels_composition() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.ime_preedit("ka");
    h.ime_preedit("");
    assert_eq!(h.ui()[name].preedit_text(), "");
    assert_eq!(h.ui()[name].text(), "Arial", "cancel commits nothing");
}

#[test]
fn a_composed_dead_key_inserts_once() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    // A dead acute has no text; the next key carries the composed character.
    h.press_key_text(Key::Other, None);
    h.press_key_text(Key::Char('e'), Some("é"));
    assert_eq!(h.ui()[name].text(), "Arialé");
    assert_eq!(h.ui()[name].caret(), 6);
}

#[test]
fn a_dead_key_and_space_insert_the_accent() {
    let mut h = harness();
    let name = h.app().name;
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key_text(Key::Other, None);
    h.press_key_text(Key::Space, Some("´"));
    assert_eq!(h.ui()[name].text(), "Arial´");
}

#[test]
fn widgets_report_role_name_and_state() {
    let h = harness();
    let bold = h.find::<CheckBox<Msg>>("Bold").expect("found by name");
    assert_eq!(bold, h.app().bold);
    let info = h.accessible(bold).unwrap();
    assert_eq!(info.role, bevel::Role::CheckBox);
    assert_eq!(info.checked, Some(CheckState::Unchecked));
    let name = h.accessible(h.app().name).unwrap();
    assert_eq!(name.value.as_deref(), Some("Arial"));
}

#[test]
fn renders_in_both_built_in_schemes() {
    let mut h = harness();
    let form = h.app().form;
    let _ = form;
    h.assert_snapshot("font_dialog_standard");
    h.ui().set_scheme(bevel::Scheme::windows_classic());
    h.assert_snapshot("font_dialog_classic");
}
